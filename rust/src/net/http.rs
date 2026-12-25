//! Shared HTTP plumbing: the wallet's standard reqwest client, the Tor and
//! Nym request primitives, the [`Route`] that applies the selected transport
//! to a request, and one retry policy for idempotent GETs.

use anyhow::{anyhow, Result};
use http_body_util::{BodyExt, Full};
use hyper::{
    body::Bytes,
    rt::{Read, ReadBufCursor, Write},
    Method, Request, Uri,
};
use hyper_rustls::HttpsConnectorBuilder;
use hyper_util::{
    client::legacy::{
        connect::{Connected, Connection},
        Client as HyperClient,
    },
    rt::{TokioExecutor, TokioIo},
};
use rand::RngExt;
use std::{
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};
use tokio::time::sleep;
use tower::service_fn;

/// A bounded response returned by the Tor and Nym HTTP clients.
///
/// This is intentionally owned: the stream can be released immediately
/// after the complete response has been read, and callers never accidentally
/// fall back to a direct reqwest connection while consuming its body.
pub struct StreamHttpResponse {
    pub status: u16,
    pub headers: hyper::HeaderMap,
    pub body: Vec<u8>,
}

/// Gives a stream the wallet opens itself the connection metadata Hyper's
/// pooled client requires. I/O is delegated unchanged to `TokioIo`.
pub(crate) struct StreamConnection<S>(pub(crate) TokioIo<S>);

impl<S> Connection for StreamConnection<S> {
    fn connected(&self) -> Connected {
        Connected::new()
    }
}

impl<S: tokio::io::AsyncRead + Unpin> Read for StreamConnection<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: ReadBufCursor<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl<S: tokio::io::AsyncWrite + Unpin> Write for StreamConnection<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

/// Performs a regular HTTP(S) request over an isolated Arti circuit.
///
/// It is the transport primitive used when a caller has selected Tor. It
/// keeps DNS resolution inside Tor and applies the deadline to connect,
/// request, and body read.
pub async fn tor_request(
    method: Method,
    url: &str,
    body: Vec<u8>,
    headers: &[(String, String)],
    timeout: Duration,
    max_response_bytes: usize,
) -> Result<StreamHttpResponse> {
    let open = |host: String, port: u16| async move {
        let tor = crate::api::coin::get_tor_client().await.lock().await;
        let stream = tor.isolated_client().connect((host.as_str(), port)).await?;
        Ok::<_, anyhow::Error>(stream)
    };
    request_over("Tor", open, method, url, body, headers, timeout, timeout, max_response_bytes).await
}

/// How long a Nym response body may go without data before the request is
/// given up: a mixnet stream can stall for good, and a shorter wait lets the
/// next try start sooner (#1790).
#[cfg(feature = "nym")]
const NYM_BODY_IDLE: Duration = Duration::from_secs(60);

/// Performs a regular HTTP(S) request through the Nym mixnet.
///
/// It is the transport primitive used when a caller has selected Nym. Each
/// request opens a fresh TCP stream, but every stream goes through the one
/// shared mixnet tunnel: unlike Tor circuits, Nym requests are not isolated
/// from each other or from the server connection. DNS is resolved over the
/// mixnet. The deadline applies as it does for Tor, except that a body
/// without data for [`NYM_BODY_IDLE`] fails sooner.
#[cfg(feature = "nym")]
pub async fn nym_request(
    method: Method,
    url: &str,
    body: Vec<u8>,
    headers: &[(String, String)],
    timeout: Duration,
    max_response_bytes: usize,
) -> Result<StreamHttpResponse> {
    let open = |host: String, port: u16| async move { crate::net::nym::nym_connect(&host, port).await };
    let idle = timeout.min(NYM_BODY_IDLE);
    request_over("Nym", open, method, url, body, headers, timeout, idle, max_response_bytes).await
}

/// Without the `nym` feature, a Nym request fails before it is sent.
#[cfg(not(feature = "nym"))]
pub async fn nym_request(
    _method: Method,
    _url: &str,
    _body: Vec<u8>,
    _headers: &[(String, String)],
    _timeout: Duration,
    _max_response_bytes: usize,
) -> Result<StreamHttpResponse> {
    Err(anyhow!("Nym transport is not enabled in this build"))
}

/// One HTTP(S) request over streams from `open`, which connects to a host
/// and port. TLS runs on top against the host name. `timeout` covers getting
/// the response headers and `idle` each body frame; a body over
/// `max_response_bytes` is not read to its end. `network` names the
/// transport in errors.
#[allow(clippy::too_many_arguments)]
async fn request_over<F, Fut, S>(
    network: &'static str,
    open: F,
    method: Method,
    url: &str,
    body: Vec<u8>,
    headers: &[(String, String)],
    timeout: Duration,
    idle: Duration,
    max_response_bytes: usize,
) -> Result<StreamHttpResponse>
where
    F: Fn(String, u16) -> Fut + Clone + Send + Sync + 'static,
    Fut: std::future::Future<Output = Result<S>> + Send + 'static,
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let uri: Uri = url.parse()?;
    let host = uri
        .host()
        .ok_or_else(|| anyhow!("HTTP URL has no host"))?
        .to_owned();
    let port = uri.port_u16().unwrap_or_else(|| {
        if uri.scheme_str() == Some("https") {
            443
        } else {
            80
        }
    });
    let connector = service_fn(move |_uri: Uri| {
        let host = host.clone();
        let open = open.clone();
        async move {
            let stream = open(host, port).await?;
            Ok::<_, anyhow::Error>(StreamConnection(TokioIo::new(stream)))
        }
    });
    // The roots built into the app, as for the wallet's server: the system's
    // are not found on Android, where they are not in an OpenSSL folder.
    let https = HttpsConnectorBuilder::new()
        .with_webpki_roots()
        .https_or_http()
        .enable_http1()
        .enable_http2()
        .wrap_connector(connector);
    let client: HyperClient<_, Full<Bytes>> =
        HyperClient::builder(TokioExecutor::new()).build(https);
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let request = request.body(Full::new(Bytes::from(body)))?;
    let response = tokio::time::timeout(timeout, client.request(request))
        .await
        .map_err(|_| anyhow!("{network} HTTP request timed out"))??;
    let status = response.status().as_u16();
    if response
        .headers()
        .get(hyper::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|length| length > max_response_bytes)
    {
        return Err(anyhow!("{network} HTTP response exceeds the body limit"));
    }
    let (parts, mut response_body) = response.into_parts();
    let mut response_bytes = Vec::new();
    while let Some(frame) = tokio::time::timeout(idle, response_body.frame())
        .await
        .map_err(|_| anyhow!("{network} HTTP response body timed out"))?
    {
        let frame = frame?;
        if let Some(chunk) = frame.data_ref() {
            if response_bytes.len().saturating_add(chunk.len()) > max_response_bytes {
                return Err(anyhow!("{network} HTTP response exceeds the body limit"));
            }
            response_bytes.extend_from_slice(chunk);
        }
    }
    Ok(StreamHttpResponse {
        status,
        headers: parts.headers,
        body: response_bytes,
    })
}

/// Performs a regular HTTP(S) GET over an isolated Arti circuit.
pub async fn tor_get(url: &str, timeout: Duration) -> Result<StreamHttpResponse> {
    tor_request(Method::GET, url, Vec::new(), &[], timeout, usize::MAX).await
}

/// Retry policy for idempotent GETs: up to [RetryPolicy::attempts] total
/// tries, sleeping `base_delay * rate^(n-1)` before every try `n`. The
/// rate must be >= 1.0.
#[derive(Clone, Copy, Debug)]
pub struct RetryPolicy {
    pub attempts: u32,
    /// Choose a random first URL before rotating through the list.
    pub randomize_first: bool,
    pub base_delay: Duration,
    pub rate: f64,
}

impl RetryPolicy {
    /// Sets whether to choose a random first URL.
    pub fn randomize_first(mut self, randomize_first: bool) -> Self {
        self.randomize_first = randomize_first;
        self
    }
}

impl Default for RetryPolicy {
    /// Three tries, waiting 500 ms, 1 s, then 2 s before each try.
    fn default() -> Self {
        Self {
            attempts: 3,
            randomize_first: true,
            base_delay: Duration::from_millis(500),
            rate: 2.0,
        }
    }
}

/// Resolves the external proxy URL for the selected transport.
/// Transport 3 uses the configured proxy; other transports return an empty URL.
pub fn proxy_url(transport: u8, proxy: &str) -> &str {
    if transport == 3 {
        proxy
    } else {
        ""
    }
}

/// How a GET leaves the wallet: the selected transport applied to HTTP.
///
/// The selectors are the wallet's: `0` direct, `1` Tor, `2` Nym, `3` the
/// external proxy. One route serves every request of an operation.
pub enum Route {
    /// A reqwest client: direct, or through the external proxy.
    Direct(reqwest::Client),
    /// One isolated Arti circuit per request. Redirects are not followed.
    Tor {
        timeout: Duration,
        max_response_bytes: usize,
    },
    /// A fresh stream per request through the shared mixnet tunnel; see
    /// [`nym_request`]. Redirects are not followed. In a build without the
    /// `nym` feature, every request fails before it is sent.
    Nym {
        timeout: Duration,
        max_response_bytes: usize,
    },
}

impl Route {
    /// The route for `transport`, with `proxy` for transport 3 and `timeout`
    /// applied to each request. Bodies are not capped; see [`Route::capped`].
    pub fn new(transport: u8, proxy: &str, timeout: Duration) -> Result<Self> {
        match transport {
            0 => Ok(Self::Direct(client("", timeout)?)),
            1 => Ok(Self::Tor {
                timeout,
                max_response_bytes: usize::MAX,
            }),
            2 => Ok(Self::Nym {
                timeout,
                max_response_bytes: usize::MAX,
            }),
            3 => Ok(Self::Direct(client(proxy, timeout)?)),
            other => Err(anyhow!("unsupported transport {other}")),
        }
    }

    /// Caps the body of a Tor or Nym response, which is read whole into
    /// memory. The reqwest route reads whole bodies uncapped as it always has.
    pub fn capped(self, max_response_bytes: usize) -> Self {
        match self {
            Self::Tor { timeout, .. } => Self::Tor {
                timeout,
                max_response_bytes,
            },
            Self::Nym { timeout, .. } => Self::Nym {
                timeout,
                max_response_bytes,
            },
            other => other,
        }
    }

    /// One GET; a response outside 2xx is a failure, as `error_for_status`
    /// makes it on the reqwest route.
    async fn get_once(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse> {
        match self {
            Self::Direct(client) => {
                let mut request = client.get(url);
                for (name, value) in headers {
                    request = request.header(name, value);
                }
                let response = request.send().await?.error_for_status()?;
                let status = response.status();
                let headers = response.headers().clone();
                let body = response.bytes().await?;
                Ok(HttpResponse {
                    status,
                    headers,
                    body,
                })
            }
            Self::Tor {
                timeout,
                max_response_bytes,
            }
            | Self::Nym {
                timeout,
                max_response_bytes,
            } => {
                let response = stream_request(
                    matches!(self, Self::Tor { .. }),
                    Method::GET,
                    url,
                    Vec::new(),
                    headers,
                    *timeout,
                    *max_response_bytes,
                )
                .await?;
                let status = reqwest::StatusCode::from_u16(response.status)?;
                if !status.is_success() {
                    return Err(anyhow!("HTTP status {status}"));
                }
                Ok(HttpResponse {
                    status,
                    headers: response.headers,
                    body: Bytes::from(response.body),
                })
            }
        }
    }

    /// One request, with no retry. Any status is an answer, returned with
    /// its headers and a body of at most `max_bytes`; only a failure to get
    /// one is an error.
    pub async fn request(
        &self,
        method: Method,
        url: &str,
        body: Vec<u8>,
        headers: &[(String, String)],
        max_bytes: usize,
    ) -> Result<HttpResponse> {
        match self {
            Self::Direct(client) => {
                let mut request = client.request(method, url).body(body);
                for (name, value) in headers {
                    request = request.header(name, value);
                }
                let mut response = request.send().await?;
                let status = response.status();
                let headers = response.headers().clone();
                let mut bytes = Vec::new();
                while let Some(chunk) = response.chunk().await? {
                    if bytes.len().saturating_add(chunk.len()) > max_bytes {
                        return Err(anyhow!("HTTP response exceeds the body limit"));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok(HttpResponse {
                    status,
                    headers,
                    body: Bytes::from(bytes),
                })
            }
            Self::Tor {
                timeout,
                max_response_bytes,
            }
            | Self::Nym {
                timeout,
                max_response_bytes,
            } => {
                let limit = max_bytes.min(*max_response_bytes);
                let response = stream_request(
                    matches!(self, Self::Tor { .. }),
                    method,
                    url,
                    body,
                    headers,
                    *timeout,
                    limit,
                )
                .await?;
                Ok(HttpResponse {
                    status: reqwest::StatusCode::from_u16(response.status)?,
                    headers: response.headers,
                    body: Bytes::from(response.body),
                })
            }
        }
    }
}

/// One request of the Tor route (`tor`) or the Nym route.
async fn stream_request(
    tor: bool,
    method: Method,
    url: &str,
    body: Vec<u8>,
    headers: &[(String, String)],
    timeout: Duration,
    max_response_bytes: usize,
) -> Result<StreamHttpResponse> {
    if tor {
        tor_request(method, url, body, headers, timeout, max_response_bytes).await
    } else {
        nym_request(method, url, body, headers, timeout, max_response_bytes).await
    }
}

/// Builds the wallet's reqwest client: user agent, per-request timeout, and
/// an optional proxy URL ("http://…", "socks5h://…"; empty = direct).
///
/// `ZKOOL_EXTRA_ROOT_CERT_PATH` may name one PEM CA certificate. It is useful
/// for an explicitly configured private service, such as the local HTTPS
/// fixture used by the voting E2E test; normal wallet operation leaves it unset.
pub fn client(proxy: &str, timeout: Duration) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent("zkool/1.0")
        .timeout(timeout);
    if let Ok(path) = std::env::var("ZKOOL_EXTRA_ROOT_CERT_PATH") {
        let pem = std::fs::read(&path)
            .map_err(|error| anyhow!("read extra root certificate {path}: {error}"))?;
        let certificate = reqwest::Certificate::from_pem(&pem)
            .map_err(|error| anyhow!("parse extra root certificate {path}: {error}"))?;
        builder = builder.add_root_certificate(certificate);
    }
    if !proxy.is_empty() {
        builder = builder.proxy(reqwest::Proxy::all(proxy)?);
    }
    Ok(builder.build()?)
}

/// A response with its body already read. For a GET the read happens inside
/// [`http_get`]'s loop, so a body cut short by a reset or a timeout is one
/// failed attempt like any other, and the next URL is tried (#1434).
#[derive(Debug)]
pub struct HttpResponse {
    pub status: reqwest::StatusCode,
    pub headers: reqwest::header::HeaderMap,
    pub body: Bytes,
}

impl HttpResponse {
    /// The body parsed as JSON.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        Ok(serde_json::from_slice(&self.body)?)
    }

    /// The body as UTF-8 text.
    pub fn text(&self) -> Result<String> {
        Ok(String::from_utf8(self.body.to_vec())?)
    }

    /// The body.
    pub fn bytes(&self) -> Bytes {
        self.body.clone()
    }
}

/// GETs candidate URLs over `route` in round-robin order, advancing after
/// each transport failure, HTTP 4xx/5xx response or failed body read, and
/// wrapping after the last URL. [RetryPolicy::attempts] limits total
/// requests across all URLs. Each call starts at the first URL unless
/// `policy.randomize_first` selects a random starting index. The body is
/// read before a response is returned, so every caller's read is covered by
/// the retries. Without the `nym` feature, the Nym route fails here without
/// a retry.
pub async fn http_get<S: AsRef<str>>(
    route: &Route,
    urls: &[S],
    policy: RetryPolicy,
) -> Result<HttpResponse> {
    http_get_with_headers(route, urls, &[], policy).await
}

/// [`http_get`] with request headers, such as a `Range`.
pub async fn http_get_with_headers<S: AsRef<str>>(
    route: &Route,
    urls: &[S],
    headers: &[(String, String)],
    policy: RetryPolicy,
) -> Result<HttpResponse> {
    if urls.is_empty() {
        return Err(anyhow!("GET requires at least one URL"));
    }
    #[cfg(not(feature = "nym"))]
    if matches!(route, Route::Nym { .. }) {
        return route.get_once(urls[0].as_ref(), headers).await;
    }
    let start = if policy.randomize_first {
        rand::rng().random_range(0..urls.len())
    } else {
        0
    };
    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 1..=policy.attempts.max(1) {
        let url = urls[(start + (attempt - 1) as usize) % urls.len()].as_ref();
        sleep(
            policy
                .base_delay
                .mul_f64(policy.rate.powi((attempt - 1) as i32)),
        )
        .await;
        match route.get_once(url, headers).await {
            Ok(response) => return Ok(response),
            Err(e) => last_err = Some(anyhow!("GET {url}: {e}")),
        }
    }
    Err(last_err.expect("attempts is at least 1"))
}

#[cfg(test)]
mod tests {
    use super::{http_get, proxy_url, tor_get, RetryPolicy, Route};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn immediate_policy(attempts: u32) -> RetryPolicy {
        RetryPolicy {
            attempts,
            randomize_first: false,
            base_delay: Duration::ZERO,
            rate: 1.0,
        }
    }

    #[tokio::test]
    async fn rejects_empty_url_list() {
        let route = Route::Direct(reqwest::Client::new());
        let error = http_get(&route, &[] as &[&str], immediate_policy(3))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("at least one URL"));
    }

    #[tokio::test]
    async fn rotates_and_wraps_after_failed_requests() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let urls = [format!("{base}/first"), format!("{base}/second")];
        let server = tokio::spawn(async move {
            for (path, status) in [
                ("first", "503 Unavailable"),
                ("second", "500 Error"),
                ("first", "200 OK"),
            ] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                assert!(request.starts_with(format!("GET /{path} HTTP/1.1\r\n").as_bytes()));
                socket
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
            }
        });
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        let response = tokio::time::timeout(
            Duration::from_secs(5),
            http_get(&route, &urls, immediate_policy(3)),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(response.status, reqwest::StatusCode::OK);
        server.await.unwrap();
    }

    /// A POST carries its body, any status is an answer, and a body over the
    /// limit is not read to its end.
    #[tokio::test]
    async fn a_request_returns_any_status_and_a_bounded_body() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/q", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"query") {
                    request.push(socket.read_u8().await.unwrap());
                }
                assert!(request.starts_with(b"POST /q HTTP/1.1\r\n"));
                socket
                    .write_all(b"HTTP/1.1 410 Gone\r\nContent-Length: 4\r\nConnection: close\r\n\r\nbody")
                    .await
                    .unwrap();
            }
        });
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        let post = |limit| route.request(hyper::Method::POST, &url, b"query".to_vec(), &[], limit);
        let response = post(4).await.unwrap();
        assert_eq!(response.status, 410);
        assert_eq!(&response.body[..], b"body");
        let error = post(3).await.unwrap_err();
        assert!(error.to_string().contains("body limit"), "{error}");
        server.await.unwrap();
    }

    /// A request carries its headers.
    #[tokio::test]
    async fn a_request_sends_its_headers() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/q", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            String::from_utf8(request).unwrap().to_lowercase()
        });
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        let headers = [("X-API-Key".to_owned(), "key".to_owned())];
        let response = route
            .request(hyper::Method::GET, &url, Vec::new(), &headers, 16)
            .await
            .unwrap();
        assert_eq!(response.status, 204);
        assert!(server.await.unwrap().contains("\r\nx-api-key: key\r\n"));
    }

    /// Answers one request with a 429 carrying the headers Transparent PIR
    /// reads (#1788), and returns the URL it serves.
    async fn serve_headers() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/q", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket
                .write_all(
                    b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\n\
                      X-Txid-Map-Sha256: abcd\r\nContent-Length: 4\r\n\
                      Connection: close\r\n\r\nbusy",
                )
                .await
                .unwrap();
        });
        url
    }

    fn assert_pir_headers(headers: &hyper::HeaderMap) {
        assert_eq!(headers.get("retry-after").unwrap(), "7");
        assert_eq!(headers.get("x-txid-map-sha256").unwrap(), "abcd");
    }

    /// A request returns every response header.
    #[tokio::test]
    async fn a_request_returns_its_headers() {
        let url = serve_headers().await;
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        let response = route
            .request(hyper::Method::GET, &url, Vec::new(), &[], 16)
            .await
            .unwrap();
        assert_eq!(response.status, 429);
        assert_pir_headers(&response.headers);
    }

    /// The Tor and Nym requests keep every response header too; plain TCP
    /// stands in for their streams.
    #[tokio::test]
    async fn a_stream_request_returns_its_headers() {
        // The app installs it at startup (api::init).
        let _ = rustls::crypto::ring::default_provider().install_default();
        let url = serve_headers().await;
        let open = |host: String, port: u16| async move {
            Ok::<_, anyhow::Error>(tokio::net::TcpStream::connect((host.as_str(), port)).await?)
        };
        let timeout = Duration::from_secs(5);
        let response = super::request_over(
            "TCP",
            open,
            hyper::Method::GET,
            &url,
            Vec::new(),
            &[],
            timeout,
            timeout,
            16,
        )
        .await
        .unwrap();
        assert_eq!(response.status, 429);
        assert_pir_headers(&response.headers);
        assert_eq!(response.body, b"busy");
    }

    /// V12 F-19 (#1434): a 200 whose body is cut short is one failed attempt,
    /// and the next URL is requested.
    #[tokio::test]
    async fn advances_after_a_body_cut_short() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let urls = [format!("{base}/short"), format!("{base}/whole")];
        let server = tokio::spawn(async move {
            let mut paths = Vec::new();
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                let request = String::from_utf8(request).unwrap();
                let path = request.split_whitespace().nth(1).unwrap().to_string();
                let response: &[u8] = if path == "/short" {
                    // 128 bytes announced, a few sent, then the connection closes.
                    b"HTTP/1.1 200 OK\r\nContent-Length: 128\r\nConnection: close\r\n\r\nabc"
                } else {
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nwhole"
                };
                socket.write_all(response).await.unwrap();
                socket.shutdown().await.unwrap();
                paths.push(path);
            }
            paths
        });
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        let response = tokio::time::timeout(
            Duration::from_secs(5),
            http_get(&route, &urls, immediate_policy(2)),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(response.text().unwrap(), "whole");
        assert_eq!(server.await.unwrap(), ["/short", "/whole"]);
    }

    #[tokio::test]
    async fn randomized_start_preserves_round_robin_order() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let urls: Vec<_> = (0..3).map(|i| format!("{base}/{i}")).collect();
        let server = tokio::spawn(async move {
            let mut indices = Vec::new();
            for attempt in 0..4 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                let request = String::from_utf8(request).unwrap();
                let index: usize = request
                    .split_whitespace()
                    .nth(1)
                    .unwrap()
                    .trim_start_matches('/')
                    .parse()
                    .unwrap();
                indices.push(index);
                let status = if attempt == 3 {
                    "200 OK"
                } else {
                    "503 Unavailable"
                };
                socket
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
            }
            for pair in indices.windows(2) {
                assert_eq!(pair[1], (pair[0] + 1) % 3);
            }
        });
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        tokio::time::timeout(
            Duration::from_secs(5),
            http_get(
                &route,
                &urls,
                RetryPolicy {
                    randomize_first: true,
                    ..immediate_policy(4)
                },
            ),
        )
        .await
        .unwrap()
        .unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn advances_after_transport_failure_and_returns_last_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket
                .write_all(
                    b"HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
        });
        let route = Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap());
        let error = tokio::time::timeout(
            Duration::from_secs(5),
            http_get(&route, &["invalid-url", &url], immediate_policy(2)),
        )
        .await
        .unwrap()
        .unwrap_err();
        assert!(error.to_string().contains(&url));
        assert!(error.to_string().contains("503"));
        server.await.unwrap();
    }

    #[test]
    fn external_proxy_only_for_transport_three() {
        assert_eq!(
            proxy_url(3, "socks5://127.0.0.1:1080"),
            "socks5://127.0.0.1:1080"
        );
        assert_eq!(proxy_url(3, ""), "");
        for transport in 0..3 {
            assert_eq!(proxy_url(transport, "socks5://x"), "");
        }
    }

    #[tokio::test]
    async fn tor_get_rejects_an_invalid_url_before_opening_a_route() {
        assert!(tor_get("not a URL", Duration::from_secs(1)).await.is_err());
    }

    /// Without the `nym` feature, Nym fails before any request and without
    /// the retry delays: the listener never sees a connection.
    #[cfg(not(feature = "nym"))]
    #[tokio::test]
    async fn nym_route_fails_before_sending_without_the_feature() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let route = Route::new(2, "", Duration::from_secs(1)).unwrap();
        let error = tokio::time::timeout(
            Duration::from_millis(200),
            http_get(&route, &[&url], RetryPolicy::default()),
        )
        .await
        .unwrap()
        .unwrap_err();
        assert!(error.to_string().contains("not enabled in this build"), "{error}");
        assert!(tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err());
    }

    /// An invalid URL fails before the mixnet tunnel is bootstrapped.
    #[cfg(feature = "nym")]
    #[tokio::test]
    async fn nym_route_rejects_an_invalid_url_before_opening_a_tunnel() {
        let route = Route::new(2, "", Duration::from_secs(1)).unwrap();
        let result = tokio::time::timeout(
            Duration::from_millis(200),
            http_get(&route, &["not a URL"], immediate_policy(1)),
        )
        .await
        .unwrap();
        assert!(result.is_err());
    }

    /// Live: a GET through the Nym mixnet. Run by hand with `--ignored`.
    #[cfg(feature = "nym")]
    #[tokio::test]
    #[ignore = "needs the Nym mixnet"]
    async fn nym_route_gets_a_page_over_the_mixnet() {
        // The app installs it at startup (api::init).
        let _ = rustls::crypto::ring::default_provider().install_default();
        let route = Route::new(2, "", Duration::from_secs(120)).unwrap();
        let started = std::time::Instant::now();
        let response = http_get(&route, &["https://example.com/"], RetryPolicy::default())
            .await
            .unwrap();
        eprintln!(
            "GET over Nym: {} bytes in {:?}",
            response.body.len(),
            started.elapsed()
        );
        assert_eq!(response.status, reqwest::StatusCode::OK);
        assert!(!response.body.is_empty());
    }

    #[tokio::test]
    async fn tor_route_rejects_an_invalid_url_before_opening_a_circuit() {
        let route = Route::new(1, "", Duration::from_secs(1)).unwrap();
        assert!(http_get(&route, &["not a URL"], immediate_policy(1))
            .await
            .is_err());
    }

    #[test]
    fn routes_follow_the_transport_selector() {
        assert!(matches!(
            Route::new(0, "socks5://x", Duration::from_secs(1)).unwrap(),
            Route::Direct(_)
        ));
        assert!(matches!(
            Route::new(1, "", Duration::from_secs(1)).unwrap().capped(8),
            Route::Tor {
                max_response_bytes: 8,
                ..
            }
        ));
        assert!(matches!(
            Route::new(2, "", Duration::from_secs(1)).unwrap().capped(8),
            Route::Nym {
                max_response_bytes: 8,
                ..
            }
        ));
        assert!(matches!(
            Route::new(3, "socks5://127.0.0.1:1080", Duration::from_secs(1)).unwrap(),
            Route::Direct(_)
        ));
        assert!(Route::new(4, "", Duration::from_secs(1)).is_err());
    }
}
