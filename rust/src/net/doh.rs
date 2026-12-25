//! DNS over HTTPS through the wallet's connection (#1801).
//!
//! A TXT lookup asks a public resolver, contacted by its IP address, over
//! the wallet's transport: direct, Tor, Nym or the proxy. The system's DNS is
//! never used, and nothing is asked offline. The resolver is not trusted with
//! the answer: hickory checks the DNSSEC signatures here, from the root keys
//! down.

use std::{
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{anyhow, bail, ensure, Context as _, Result};
use futures::{future::BoxFuture, stream, Stream, StreamExt as _};
use hickory_net::{
    dnssec::DnssecDnsHandle,
    proto::{
        dnssec::{Proof, TrustAnchors},
        op::{DnsRequest, DnsRequestOptions, DnsResponse, Message, Query, ResponseCode},
        rr::{Name, RData, RecordType},
    },
    runtime::TokioRuntimeProvider,
    xfer::DnsHandle,
    DnsError, NetError,
};
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::{body::Bytes, header, Request, Uri};
use hyper_rustls::HttpsConnectorBuilder;
use hyper_util::{
    client::legacy::Client,
    rt::{TokioExecutor, TokioIo},
};
use tower::service_fn;
use tracing::{info, warn};

use super::http::StreamConnection;
use crate::api::coin::{open_proxied_stream, Coin, ProxiedStream};

/// Quad9, then Cloudflare if Quad9 does not answer. By IP address: finding
/// them takes no DNS, and their certificates name the address.
const RESOLVERS: [&str; 2] = ["9.9.9.9", "1.1.1.1"];
/// How long one resolver has for a whole lookup. Twice this is the most a
/// lookup takes: 20 s directly and 60 s over Tor, Nym or a proxy.
const DIRECT_LIMIT: Duration = Duration::from_secs(10);
const RELAYED_LIMIT: Duration = Duration::from_secs(30);
/// The largest DNS message there is.
const MAX_REPLY: usize = 65_535;
/// How many aliases (CNAME) are followed.
const MAX_ALIASES: usize = 8;

/// What the DNSSEC signatures say about an answer. One whose signatures are
/// missing or wrong is an error, not a status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnssecStatus {
    /// Signed from the root down.
    Verified,
    /// The parent zone proves that the domain does not use DNSSEC.
    Unsigned,
}

/// The TXT records of a name, each with its strings joined.
#[derive(Debug, PartialEq, Eq)]
pub struct TxtAnswer {
    pub records: Vec<Vec<u8>>,
    pub status: DnssecStatus,
}

/// Looks the TXT records of `fqdn` up through the connection of `c`.
pub async fn lookup_txt(c: &Coin, fqdn: &str) -> Result<TxtAnswer> {
    let transport = c.http_transport()?;
    let limit = if transport == 0 {
        DIRECT_LIMIT
    } else {
        RELAYED_LIMIT
    };
    let session = |resolver: &str| https_session(transport, &c.proxy, resolver);
    lookup_with(session, Arc::new(TrustAnchors::default()), fqdn, limit).await
}

/// Sends one DNS message to a resolver and returns its reply.
type Exchange = Arc<dyn Fn(Vec<u8>) -> BoxFuture<'static, Result<Vec<u8>>> + Send + Sync>;

/// Why a resolver gave no usable answer.
enum Failure {
    /// It could not be asked; another one may answer.
    NoAnswer(anyhow::Error),
    /// It answered, and that settles it.
    Refused(anyhow::Error),
}

async fn lookup_with(
    session: impl Fn(&str) -> Result<Exchange>,
    anchors: Arc<TrustAnchors>,
    fqdn: &str,
    limit: Duration,
) -> Result<TxtAnswer> {
    let name = Name::from_utf8(fqdn).with_context(|| format!("{fqdn} is not a DNS name"))?;
    let mut reasons = vec![];
    for resolver in RESOLVERS {
        let asked = ask(session(resolver)?, anchors.clone(), &name);
        let reason = match tokio::time::timeout(limit, asked).await {
            Ok(Ok(answer)) => return Ok(answer),
            Ok(Err(Failure::Refused(e))) => return Err(e),
            Ok(Err(Failure::NoAnswer(e))) => format!("{e:#}"),
            Err(_) => format!("no answer within {} s", limit.as_secs()),
        };
        warn!("DNS over HTTPS: {resolver} did not answer: {reason}");
        reasons.push(format!("{resolver}: {reason}"));
    }
    bail!("No DNS server answered ({})", reasons.join("; "))
}

/// One lookup from one resolver, with every query that checking its
/// signatures takes.
async fn ask(
    exchange: Exchange,
    anchors: Arc<TrustAnchors>,
    name: &Name,
) -> Result<TxtAnswer, Failure> {
    let handle = Handle {
        exchange,
        failure: Default::default(),
    };
    let failure = handle.failure.clone();
    let mut options = DnsRequestOptions::default();
    options.use_edns = true;
    options.edns_set_dnssec_ok = true;
    let response = DnssecDnsHandle::with_trust_anchor(handle, anchors)
        .lookup(Query::query(name.clone(), RecordType::TXT), options)
        .next()
        .await;
    judge(name, response).map_err(|e| {
        // A query that failed on the way leaves signatures unchecked, which
        // looks the same as wrong ones.
        match failure.lock().unwrap().take() {
            Some(reason) => Failure::NoAnswer(reason),
            None => Failure::Refused(e),
        }
    })
}

/// The TXT records of `name` in a checked response, and what their
/// signatures say.
fn judge(name: &Name, response: Option<Result<DnsResponse, NetError>>) -> Result<TxtAnswer> {
    let shown = name.to_string();
    let shown = shown.trim_end_matches('.');
    let invalid = || {
        anyhow!("The DNSSEC signatures of {shown} are not valid: the answer may have been tampered with")
    };
    // The weakest proof the answer rests on.
    let (response, mut verified) = match response {
        Some(Ok(response)) => (response, true),
        // The proof that comes with an answer from a wildcard record.
        Some(Err(NetError::Dns(DnsError::Nsec {
            response, proof, ..
        }))) if proof == Proof::Insecure => (*response, false),
        Some(Err(NetError::Dns(DnsError::Nsec { .. }))) => return Err(invalid()),
        Some(Err(e)) => return Err(anyhow!("The DNS lookup of {shown} failed: {e}")),
        None => bail!("The DNS lookup of {shown} gave nothing"),
    };
    let mut check = |proof: Proof| match proof {
        Proof::Secure => Ok(()),
        Proof::Insecure => {
            verified = false;
            Ok(())
        }
        Proof::Bogus | Proof::Indeterminate => Err(invalid()),
    };
    // Only the records at the name asked, or where its aliases lead: a
    // correctly signed record of another name is no answer.
    let mut at = name.clone();
    for _ in 0..MAX_ALIASES {
        let alias = response.answers.iter().find_map(|r| match &r.data {
            RData::CNAME(target) if r.name == at => Some((target.0.clone(), r.proof)),
            _ => None,
        });
        let Some((target, proof)) = alias else { break };
        check(proof)?;
        at = target;
    }
    let mut records = vec![];
    for record in response.answers.iter().filter(|r| r.name == at) {
        if let RData::TXT(txt) = &record.data {
            check(record.proof)?;
            // A record over 255 bytes comes in several strings.
            records.push(txt.txt_data.concat());
        }
    }
    ensure!(!records.is_empty(), "{shown} has no TXT record");
    let status = if verified {
        DnssecStatus::Verified
    } else {
        DnssecStatus::Unsigned
    };
    Ok(TxtAnswer { records, status })
}

/// The transport under hickory's DNSSEC validation.
#[derive(Clone)]
struct Handle {
    exchange: Exchange,
    /// The first query that got no answer. Validation goes on without it and
    /// only reports a signature it could not check.
    failure: Arc<Mutex<Option<anyhow::Error>>>,
}

impl Handle {
    async fn answer(&self, request: DnsRequest) -> Result<DnsResponse> {
        let mut message = request.to_vec()?;
        // RFC 8484 wants id 0. Checking disabled: the resolver returns what
        // it would reject, and the wallet judges it.
        let id = [message[0], message[1]];
        message[..2].fill(0);
        message[3] |= 0x10;
        let mut reply = (self.exchange)(message).await?;
        ensure!(reply.len() >= 12, "the reply is too short");
        reply[..2].copy_from_slice(&id);
        let response = DnsResponse::from_message(Message::from_vec(&reply)?)?;
        let code = response.response_code;
        ensure!(
            matches!(code, ResponseCode::NoError | ResponseCode::NXDomain),
            "the server reports: {code}"
        );
        Ok(response)
    }
}

impl DnsHandle for Handle {
    type Response = Pin<Box<dyn Stream<Item = Result<DnsResponse, NetError>> + Send>>;
    type Runtime = TokioRuntimeProvider;

    fn send(&self, request: DnsRequest) -> Self::Response {
        let handle = self.clone();
        Box::pin(stream::once(async move {
            handle.answer(request).await.map_err(|e| {
                let error = NetError::from(format!("{e:#}"));
                handle.failure.lock().unwrap().get_or_insert(e);
                error
            })
        }))
    }
}

/// One HTTP/2 connection to `resolver` that carries every query of a lookup,
/// so over Tor one circuit, isolated from the wallet's other traffic.
/// Nothing in the requests names the wallet.
fn https_session(transport: u8, proxy: &str, resolver: &str) -> Result<Exchange> {
    let (host, proxy) = (resolver.to_owned(), proxy.to_owned());
    let connector = service_fn(move |_: Uri| {
        let (host, proxy) = (host.clone(), proxy.clone());
        async move {
            info!("DNS over HTTPS: connecting to {host}");
            let stream = open_stream(transport, &proxy, &host, 443).await?;
            Ok::<_, anyhow::Error>(StreamConnection(TokioIo::new(stream)))
        }
    });
    let https = HttpsConnectorBuilder::new()
        .with_webpki_roots()
        .https_only()
        .enable_http2()
        .wrap_connector(connector);
    let client: Client<_, Full<Bytes>> = Client::builder(TokioExecutor::new())
        .http2_only(true)
        .build(https);
    let url: Uri = format!("https://{resolver}/dns-query").parse()?;
    Ok(Arc::new(move |message| {
        let (client, url) = (client.clone(), url.clone());
        Box::pin(async move {
            let request = Request::post(url)
                .header(header::CONTENT_TYPE, "application/dns-message")
                .header(header::ACCEPT, "application/dns-message")
                .body(Full::new(Bytes::from(message)))?;
            let response = client.request(request).await?;
            let status = response.status();
            ensure!(status.is_success(), "HTTP status {status}");
            let body = Limited::new(response.into_body(), MAX_REPLY);
            let body = body.collect().await.map_err(|e| anyhow!("{e}"))?;
            Ok(body.to_bytes().to_vec())
        })
    }))
}

/// A stream to `host` over the wallet's transport; the selectors are those
/// of [`super::http::Route`].
async fn open_stream(transport: u8, proxy: &str, host: &str, port: u16) -> Result<ProxiedStream> {
    Ok(match transport {
        0 => Box::new(tokio::net::TcpStream::connect((host, port)).await?),
        1 => {
            let tor = crate::api::coin::get_tor_client()
                .await
                .lock()
                .await
                .isolated_client();
            Box::new(tor.connect((host, port)).await?)
        }
        #[cfg(feature = "nym")]
        2 => Box::new(crate::net::nym::nym_connect(host, port).await?),
        #[cfg(not(feature = "nym"))]
        2 => bail!("Nym transport is not enabled in this build"),
        3 => open_proxied_stream(proxy, host, port).await?,
        other => bail!("unsupported transport {other}"),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    use hickory_net::proto::{
        dnssec::{
            crypto::Ed25519SigningKey,
            rdata::{DNSSECRData, DNSKEY, NSEC, RRSIG},
            DnssecSigner, SigningKey as _,
        },
        rr::{
            rdata::{CNAME, NS, SOA, TXT},
            DNSClass, Record, RecordSet,
        },
    };

    use super::*;

    /// What a dishonest resolver does to its answers.
    #[derive(Clone, Copy, PartialEq)]
    enum Tamper {
        Nothing,
        /// Another text, under the signature of the real one.
        ChangeText,
        /// No signature on the answer.
        StripSignature,
        /// No signature nor proof anywhere.
        StripEverything,
        /// The signed record of another name.
        OtherName,
    }

    /// A root zone signed with a key of its own. It holds `alice.`, its alias
    /// `alias.`, and hands `plain.` over to a zone without DNSSEC.
    struct Zone {
        signer: DnssecSigner,
        tamper: Tamper,
    }

    fn name(s: &str) -> Name {
        Name::from_ascii(s).unwrap()
    }

    /// Longer than the 255 bytes one string of a record holds.
    fn long_text() -> String {
        format!("oa1:zec recipient_address={};", "u".repeat(400))
    }

    fn txt(owner: &str, text: &str) -> Record {
        let strings = text
            .as_bytes()
            .chunks(255)
            .map(|c| String::from_utf8(c.to_vec()).unwrap())
            .collect();
        Record::from_rdata(name(owner), 300, RData::TXT(TXT::new(strings)))
    }

    impl Zone {
        fn new(tamper: Tamper) -> Self {
            let key = Ed25519SigningKey::generate_pkcs8().unwrap();
            let key = Ed25519SigningKey::from_pkcs8(&key).unwrap();
            let dnskey = DNSKEY::from_key(&key.to_public_key().unwrap());
            let day = Duration::from_secs(86_400);
            let signer = DnssecSigner::new(dnskey, Box::new(key), Name::root(), day);
            Self { signer, tamper }
        }

        fn anchors(&self) -> Arc<TrustAnchors> {
            let mut anchors = TrustAnchors::empty();
            anchors.insert(self.signer.dnskey().public_key());
            Arc::new(anchors)
        }

        /// The record and its signature.
        fn signed(&self, record: Record) -> [Record; 2] {
            let mut set = RecordSet::new(record.name.clone(), record.record_type(), 0);
            set.insert(record.clone(), 0);
            let now = std::time::SystemTime::now().into();
            let rrsig = RRSIG::from_rrset(&set, DNSClass::IN, now, &self.signer).unwrap();
            let data = RData::DNSSEC(DNSSECRData::RRSIG(rrsig));
            let rrsig = Record::from_rdata(record.name.clone(), record.ttl, data);
            [record, rrsig]
        }

        fn reply(&self, wire: &[u8]) -> Vec<u8> {
            use RecordType as T;
            assert_eq!(wire[..2], [0, 0], "the id is not sent");
            assert_ne!(wire[3] & 0x10, 0, "checking is left to the wallet");
            let request = Message::from_vec(wire).unwrap();
            let query = request.queries[0].clone();
            let mut reply = Message::query();
            reply.add_query(query.clone());
            let owner = query.name().to_ascii();
            let is_txt = query.query_type() == T::TXT;
            match (owner.as_str(), query.query_type()) {
                (".", T::DNSKEY) => {
                    let key = DNSSECRData::DNSKEY(self.signer.to_dnskey());
                    let key = Record::from_rdata(Name::root(), 300, RData::DNSSEC(key));
                    reply.add_answers(self.signed(key));
                }
                ("alice.", T::TXT) => {
                    reply.add_answers(self.signed(txt("alice.", &long_text())));
                }
                ("alias.", T::TXT) => {
                    let alias = RData::CNAME(CNAME(name("alice.")));
                    let alias = Record::from_rdata(name("alias."), 300, alias);
                    reply.add_answers(self.signed(alias));
                    reply.add_answers(self.signed(txt("alice.", &long_text())));
                }
                ("plain.", T::NS) => {
                    let ns = RData::NS(NS(name("ns.plain.")));
                    reply.add_answer(Record::from_rdata(name("plain."), 300, ns));
                }
                ("bob.plain.", T::TXT) => {
                    reply.add_answer(txt("bob.plain.", "oa1:zec recipient_address=bob;"));
                }
                // Nothing there, with the signed proof: `plain.` is another
                // zone (NS), and has no key (no DS).
                _ => {
                    let soa = SOA::new(name("ns."), name("admin."), 1, 1, 1, 1, 300);
                    let soa = Record::from_rdata(Name::root(), 300, RData::SOA(soa));
                    reply.add_authorities(self.signed(soa));
                    let nsec = NSEC::new(Name::root(), [T::NS, T::RRSIG, T::NSEC]);
                    let nsec = RData::DNSSEC(DNSSECRData::NSEC(nsec));
                    let nsec = Record::from_rdata(name("plain."), 300, nsec);
                    reply.add_authorities(self.signed(nsec));
                }
            }
            let is_rrsig = |r: &Record| r.record_type() == T::RRSIG;
            match self.tamper {
                Tamper::ChangeText if is_txt => {
                    reply.answers[0] = txt(&owner, "oa1:zec recipient_address=mallory;");
                }
                Tamper::StripSignature if is_txt => reply.answers.retain(|r| !is_rrsig(r)),
                Tamper::StripEverything => {
                    reply.answers.retain(|r| !is_rrsig(r));
                    reply.authorities.clear();
                }
                Tamper::OtherName if is_txt => {
                    reply.answers = self.signed(txt("mallory.", "oa1:zec x=y;")).into();
                }
                _ => {}
            }
            reply.into_response().to_vec().unwrap()
        }
    }

    /// Looks `owner` up in the zone, through both resolvers if need be.
    async fn look_up(owner: &str, tamper: Tamper) -> Result<TxtAnswer> {
        let zone = Arc::new(Zone::new(tamper));
        let anchors = zone.anchors();
        let session = move |_: &str| {
            let zone = zone.clone();
            let exchange: Exchange = Arc::new(move |wire| {
                let reply = zone.reply(&wire);
                Box::pin(async move { Ok(reply) })
            });
            Ok(exchange)
        };
        lookup_with(session, anchors, owner, Duration::from_secs(10)).await
    }

    #[tokio::test]
    async fn a_signed_record_is_verified_and_joined() {
        for owner in ["alice.", "ALICE.", "alias."] {
            let answer = look_up(owner, Tamper::Nothing).await.unwrap();
            assert_eq!(answer.status, DnssecStatus::Verified, "{owner}");
            assert_eq!(answer.records, [long_text().into_bytes()], "{owner}");
        }
    }

    #[tokio::test]
    async fn a_domain_proven_without_dnssec_is_unsigned() {
        let answer = look_up("bob.plain.", Tamper::Nothing).await.unwrap();
        assert_eq!(answer.status, DnssecStatus::Unsigned);
        assert_eq!(answer.records, [b"oa1:zec recipient_address=bob;".to_vec()]);
    }

    #[tokio::test]
    async fn a_tampered_answer_is_refused() {
        for tamper in [
            Tamper::ChangeText,
            Tamper::StripSignature,
            Tamper::StripEverything,
        ] {
            let err = look_up("alice.", tamper).await.unwrap_err();
            assert!(err.to_string().contains("not valid"), "{err}");
        }
        // No proof that the domain has no DNSSEC: not taken for unsigned.
        let err = look_up("bob.plain.", Tamper::StripEverything).await;
        assert!(err.unwrap_err().to_string().contains("not valid"));
    }

    #[tokio::test]
    async fn a_signed_record_of_another_name_is_no_answer() {
        assert!(look_up("alice.", Tamper::OtherName).await.is_err());
        assert!(look_up("alias.", Tamper::OtherName).await.is_err());
    }

    #[tokio::test]
    async fn the_second_resolver_is_asked_when_the_first_does_not_answer() {
        #[derive(Clone, Copy, Debug)]
        enum Fault {
            Error,
            Silence,
            ServFail,
            /// It answers, then fails while the signatures are checked.
            Later,
        }
        for fault in [Fault::Error, Fault::Silence, Fault::ServFail, Fault::Later] {
            let zone = Arc::new(Zone::new(Tamper::Nothing));
            let anchors = zone.anchors();
            let asked = Arc::new(Mutex::new(vec![]));
            let log = asked.clone();
            let session = move |resolver: &str| {
                log.lock().unwrap().push(resolver.to_owned());
                let (zone, first) = (zone.clone(), resolver == RESOLVERS[0]);
                let queries = Arc::new(AtomicUsize::new(0));
                let exchange: Exchange = Arc::new(move |wire| {
                    let (zone, n) = (zone.clone(), queries.fetch_add(1, SeqCst));
                    Box::pin(async move {
                        let mut reply = zone.reply(&wire);
                        match fault {
                            _ if !first => {}
                            Fault::Error => bail!("no route"),
                            Fault::Silence => std::future::pending().await,
                            Fault::ServFail => reply[3] = reply[3] & 0xf0 | 2,
                            Fault::Later => ensure!(n == 0, "connection lost"),
                        }
                        Ok(reply)
                    })
                });
                Ok(exchange)
            };
            let limit = Duration::from_millis(500);
            let answer = lookup_with(session, anchors, "alice.", limit).await;
            assert_eq!(answer.unwrap().status, DnssecStatus::Verified, "{fault:?}");
            assert_eq!(*asked.lock().unwrap(), RESOLVERS, "{fault:?}");
        }
    }

    /// Two silent resolvers end the lookup, each within its limit.
    #[tokio::test]
    async fn a_lookup_without_an_answer_ends_with_the_reasons() {
        let session = |_: &str| {
            let exchange: Exchange = Arc::new(|_| Box::pin(std::future::pending()));
            Ok(exchange)
        };
        let anchors = Arc::new(TrustAnchors::default());
        let lookup = lookup_with(session, anchors, "alice.", Duration::from_millis(50));
        let lookup = tokio::time::timeout(Duration::from_secs(5), lookup);
        let err = lookup.await.unwrap().unwrap_err().to_string();
        for resolver in RESOLVERS {
            assert!(
                err.contains(&format!("{resolver}: no answer within")),
                "{err}"
            );
        }
    }

    #[tokio::test]
    async fn an_invalid_answer_does_not_ask_the_second_resolver() {
        let zone = Arc::new(Zone::new(Tamper::ChangeText));
        let anchors = zone.anchors();
        let asked = Arc::new(AtomicUsize::new(0));
        let log = asked.clone();
        let session = move |_: &str| {
            log.fetch_add(1, SeqCst);
            let zone = zone.clone();
            let exchange: Exchange = Arc::new(move |wire| {
                let reply = zone.reply(&wire);
                Box::pin(async move { Ok(reply) })
            });
            Ok(exchange)
        };
        let limit = Duration::from_secs(10);
        assert!(lookup_with(session, anchors, "alice.", limit)
            .await
            .is_err());
        assert_eq!(asked.load(SeqCst), 1);
    }

    /// The wallet's proxy sees every connection, to the resolvers by address.
    #[tokio::test]
    async fn the_queries_go_through_the_wallets_connection() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let _ = rustls::crypto::ring::default_provider().install_default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut asked = vec![];
            while asked.len() < 2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0; 1024];
                let n = stream.read(&mut buf).await.unwrap();
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                asked.push(head.lines().next().unwrap().to_owned());
                let refusal = b"HTTP/1.1 502 Bad Gateway\r\n\r\n";
                stream.write_all(refusal).await.unwrap();
            }
            asked
        });
        let c = Coin::new(None)
            .set_transport(3)
            .unwrap()
            .set_proxy(proxy)
            .unwrap();
        let err = lookup_txt(&c, "alice.example.").await.unwrap_err();
        assert!(err.to_string().contains("No DNS server answered"), "{err}");
        assert_eq!(
            server.await.unwrap(),
            [
                "CONNECT 9.9.9.9:443 HTTP/1.1",
                "CONNECT 1.1.1.1:443 HTTP/1.1"
            ]
        );
    }

    /// Live: real names, from both resolvers. Run by hand with `--ignored`;
    /// `ZKOOL_DOH_TRANSPORT` picks the transport (1 Tor, 2 Nym).
    #[tokio::test]
    #[ignore = "needs the network"]
    async fn real_names_are_judged() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let transport = std::env::var("ZKOOL_DOH_TRANSPORT").map_or(0, |t| t.parse().unwrap());
        let tor = std::env::temp_dir().join("zkool-doh-live");
        let _ = crate::api::coin::DATADIR.set(tor.to_str().unwrap().to_owned());
        for resolver in RESOLVERS {
            for (name, expected) in [
                ("donate.getmonero.org.", Some(DnssecStatus::Verified)),
                ("openalias.org.", Some(DnssecStatus::Unsigned)),
                ("dnssec-failed.org.", None),
            ] {
                let start = std::time::Instant::now();
                let answer = lookup_with(
                    |_| https_session(transport, "", resolver),
                    Arc::new(TrustAnchors::default()),
                    name,
                    RELAYED_LIMIT,
                )
                .await;
                println!("{resolver} {name} {:?} {answer:?}", start.elapsed());
                assert_eq!(answer.ok().map(|a| a.status), expected, "{name}");
            }
        }
    }
}
