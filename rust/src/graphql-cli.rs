use std::{
    io::Read,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};

use anyhow::{Context as _, Result};
use clap::Parser;
use figment::providers::{Format, Serialized, Toml};
use figment::Figment;
use jsonwebtoken::{DecodingKey, Validation};
use juniper::RootNode;
use juniper_graphql_ws::ConnectionConfig;
use rlz::api::coin::Coin;
use rlz::graphql::jwt::{AuthError, Claims};
use rlz::graphql::mutation::run_mempool_daemon;
use rlz::graphql::{mutation::Mutation, query::Query, subs::Subscription, Context};
use serde::{Deserialize, Serialize};
use warp::Filter;

type Schema = RootNode<Query, Mutation, Subscription>;

/// Validate JWT token and return claims, or AuthError if invalid
fn validate_jwt(token: &str, decoding_key: &DecodingKey) -> Result<Claims, AuthError> {
    let mut validation = Validation::new(jsonwebtoken::Algorithm::ES256);
    validation.validate_exp = true;
    jsonwebtoken::decode::<Claims>(token, decoding_key, &validation)
        .map(|data| data.claims)
        .map_err(|_| AuthError)
}

#[serde_with::skip_serializing_none]
#[derive(Parser, Serialize, Deserialize, Debug)]
pub struct Config {
    #[clap(short, long, value_parser)]
    pub config_path: Option<String>,
    #[clap(short, long, value_parser)]
    pub db_path: Option<String>,
    /// Read the database encryption password from this file.
    #[clap(long, value_parser, conflicts_with_all = ["db_password_stdin", "allow_unencrypted_database"])]
    pub db_password_file: Option<String>,
    /// Read the database encryption password from standard input.
    #[clap(long, value_parser, default_missing_value = "true", num_args = 0..=1, require_equals = false, conflicts_with_all = ["db_password_file", "allow_unencrypted_database"])]
    pub db_password_stdin: Option<bool>,
    /// Explicitly allow opening or creating an unencrypted database.
    #[clap(long, value_parser, default_missing_value = "true", num_args = 0..=1, require_equals = false, conflicts_with_all = ["db_password_file", "db_password_stdin"])]
    pub allow_unencrypted_database: Option<bool>,
    #[clap(short, long, value_parser)]
    pub lwd_url: Option<String>,
    #[clap(short, long, value_parser)]
    pub port: Option<u16>,
    /// Address on which the wallet API listens.
    #[clap(long, value_parser)]
    pub bind_address: Option<IpAddr>,
    #[clap(short, long, value_parser, default_missing_value = "true", num_args = 0..=1, require_equals = false)]
    pub no_mempool: Option<bool>,
    /// Use zebrad/zcashd JSON-RPC backend instead of lightwalletd gRPC.
    /// When set, the --lwd-url should point to the zebra RPC endpoint.
    #[clap(short = 'Z', long, value_parser, default_missing_value = "true", num_args = 0..=1, require_equals = false)]
    pub zebra: Option<bool>,
    // Note: Once set in a config file, jwt_public_key_file
    // cannot be unset by a later config source because
    // None means skip
    /// Coin type for a database being created: 0=mainnet, 1=testnet,
    /// 2=regtest, 3=ZSA regtest. Without it the filename decides. An
    /// existing database keeps its stored network either way.
    #[clap(short = 'C', long, value_parser)]
    pub coin: Option<u8>,
    #[clap(short, long, value_parser)]
    pub jwt_public_key_file: Option<String>,
    /// Start the server without JWT authentication. This grants every client full access.
    #[clap(long, value_parser, default_missing_value = "true", num_args = 0..=1, require_equals = false)]
    pub allow_unauthenticated: Option<bool>,
    #[clap(long, value_parser)]
    pub decode_tx: Option<String>,
}

fn validate_auth_config(
    jwt_public_key_file: Option<&str>,
    allow_unauthenticated: bool,
) -> Result<()> {
    if jwt_public_key_file.is_none() && !allow_unauthenticated {
        anyhow::bail!(
            "JWT authentication is required: provide --jwt-public-key-file, or explicitly pass \
             --allow-unauthenticated to grant every client full access"
        );
    }
    Ok(())
}

fn bind_address_or_default(bind_address: Option<IpAddr>) -> IpAddr {
    bind_address.unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

#[derive(Debug, PartialEq)]
enum DatabasePasswordSource<'a> {
    File(&'a str),
    Stdin,
    Unencrypted,
}

fn database_password_source(
    db_password_file: Option<&str>,
    db_password_stdin: bool,
    allow_unencrypted_database: bool,
) -> Result<DatabasePasswordSource<'_>> {
    let configured_sources = usize::from(db_password_file.is_some())
        + usize::from(db_password_stdin)
        + usize::from(allow_unencrypted_database);

    if configured_sources != 1 {
        anyhow::bail!(
            "exactly one database password option is required: --db-password-file <PATH>, \
             --db-password-stdin, or --allow-unencrypted-database"
        );
    }

    Ok(match db_password_file {
        Some(path) => DatabasePasswordSource::File(path),
        None if db_password_stdin => DatabasePasswordSource::Stdin,
        None => DatabasePasswordSource::Unencrypted,
    })
}

fn read_database_password(source: DatabasePasswordSource<'_>) -> Result<Option<String>> {
    let password = match source {
        DatabasePasswordSource::File(path) => std::fs::read_to_string(path)
            .with_context(|| format!("failed to read database password file {path}"))?,
        DatabasePasswordSource::Stdin => {
            let mut password = String::new();
            std::io::stdin()
                .read_to_string(&mut password)
                .context("failed to read database password from stdin")?;
            password
        }
        DatabasePasswordSource::Unencrypted => return Ok(None),
    };
    let password = password.trim_end_matches(['\r', '\n']).to_string();
    if password.is_empty() {
        anyhow::bail!("database password must not be empty");
    }
    Ok(Some(password))
}

#[tokio::main]
async fn main() -> Result<()> {
    rustls::crypto::ring::default_provider()
        .install_default()
        .unwrap();
    // Without an EnvFilter the subscriber is pinned at INFO and RUST_LOG is
    // silently ignored, so no debug! output from the sync path is ever visible.
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .compact()
        .finish();
    let c = Config::parse();
    let config_path = c.config_path.clone().unwrap_or("zkool.toml".to_string());
    let _ = tracing::subscriber::set_global_default(subscriber);
    let config: Config = Figment::new()
        .merge(Toml::file(&config_path))
        .merge(Serialized::defaults(c))
        .extract()?;
    let Config {
        db_path,
        db_password_file,
        db_password_stdin,
        allow_unencrypted_database,
        lwd_url,
        port,
        bind_address,
        jwt_public_key_file,
        allow_unauthenticated,
        no_mempool,
        zebra,
        coin,
        decode_tx,
        ..
    } = config;

    if let Some(hex) = decode_tx {
        use zcash_primitives::transaction::OrchardBundle;
        use zcash_primitives::transaction::Transaction;
        use zcash_protocol::consensus::BranchId;
        let bytes = hex::decode(hex.trim())?;
        for branch in [
            BranchId::Nu8,
            BranchId::Nu7,
            BranchId::Zsa,
            BranchId::Nu6_3,
            BranchId::Nu6_2,
            BranchId::Nu6_1,
            BranchId::Nu6,
            BranchId::Nu5,
        ] {
            if let Ok(tx) = Transaction::read(&mut &bytes[..], branch) {
                let txid = tx.txid();
                eprintln!("TXID: {}", hex::encode(txid.as_ref()));
                eprintln!("Branch: {branch:?}");
                eprintln!("Version: {:?}", tx.version());
                eprintln!("Consensus branch: {:?}", tx.consensus_branch_id());
                eprintln!("Transparent: {}", tx.transparent_bundle().is_some());
                eprintln!("Sapling: {}", tx.sapling_bundle().is_some());
                let oa = tx
                    .orchard_bundle()
                    .map(|b| match b {
                        OrchardBundle::OrchardVanilla(b) => b.actions().len(),
                        OrchardBundle::OrchardZSA(b) => b.actions().len(),
                    })
                    .unwrap_or(0);
                let iw = tx
                    .ironwood_bundle()
                    .map(|b| (b.actions().iter().count(), b.flags().clone()));
                eprintln!("Orchard actions: {oa}");
                if let Some((count, flags)) = iw {
                    eprintln!("Ironwood actions: {count}, flags: {flags:?}");
                } else {
                    eprintln!("Ironwood: none");
                }
                break;
            }
        }
        return Ok(());
    }
    let db_path = db_path.unwrap_or("zkool.db".to_string());
    let lwd_url = lwd_url.unwrap_or("https://zec.rocks".to_string());
    let port = port.unwrap_or(8000);
    let bind_address = bind_address_or_default(bind_address);
    let no_mempool = no_mempool.unwrap_or_default();
    let zebra = zebra.unwrap_or_default();
    let allow_unauthenticated = allow_unauthenticated.unwrap_or_default();

    validate_auth_config(jwt_public_key_file.as_deref(), allow_unauthenticated)?;
    let database_password_source = database_password_source(
        db_password_file.as_deref(),
        db_password_stdin.unwrap_or_default(),
        allow_unencrypted_database.unwrap_or_default(),
    )?;
    let database_password = read_database_password(database_password_source)?;

    let decoding_key = jwt_public_key_file
        .map(|path| {
            let pem = std::fs::read_to_string(&path)?;
            Ok::<_, anyhow::Error>(DecodingKey::from_ec_pem(pem.as_bytes())?)
        })
        .transpose()?;
    if decoding_key.is_none() {
        tracing::warn!(
            "Server is running WITHOUT authentication because --allow-unauthenticated was set. \
             Everyone has full access."
        );
    }
    let decoding_key = Arc::new(decoding_key);

    // Note: To generate a pk/sk pair
    // sk: openssl ecparam -name prime256v1 -genkey -noout -out private.pem
    // pk: openssl ec -in private.pem -pubout -out public.pem
    // convert key format: openssl pkcs8 -topk8 -nocrypt -in private.pem -out private_p8.pem
    // issue jwt: jwt encode --secret @private_p8.pem --alg ES256 --exp=<epoch secs> --sub=<account id> '{"write": true}'

    let server_type: u8 = if zebra { 1 } else { 0 };
    tracing::info!(
        "db_path {db_path} lwd_url {lwd_url} bind_address {bind_address} port {port} zebra {zebra}"
    );
    // A chosen network wins over the file name, which only decides when
    // the flag is absent. An existing wallet keeps its stored network.
    if let Some(coin) = coin {
        if !std::path::Path::new(&db_path).exists() {
            rlz::api::db::create_db(&db_path, database_password.clone(), coin).await?;
        }
    }
    let coin = Coin::new(coin)
        .open_database(db_path, database_password)
        .await?
        .set_lwd(server_type, lwd_url)?;

    // Download Sapling proving parameters to the default location
    // (typically $HOME/.zcash-params/) if they are not already on disk.
    let sapling_status = rlz::api::sapling::check_sapling_params();
    if !sapling_status.downloaded {
        tracing::info!("Sapling parameters not found, downloading …");
        rlz::api::sapling::download_sapling_params(&coin).await?;
        tracing::info!("Sapling parameters downloaded successfully");
    }

    let mut context = Context::new(coin);
    // A FROST session is wallet-wide; a token-authenticated server is
    // multi-tenant and does not offer it (#1529).
    context.frost_enabled = decoding_key.is_none();
    if !context.frost_enabled {
        tracing::info!("FROST and DKG are disabled: the server runs with token authentication");
    }
    if !no_mempool {
        tokio::spawn(run_mempool_daemon(context.clone()));
    }

    let schema = Schema::new(Query {}, Mutation {}, Subscription {});

    let ctx = context.clone();
    let dk = Arc::clone(&decoding_key); // For HTTP
    let context_extractor = warp::header::optional::<String>("authorization").and_then(
        move |auth_header: Option<String>| {
            let decoding_key = Arc::clone(&dk);
            let base_ctx = ctx.clone();
            async move {
                let token = auth_header
                    .and_then(|h| h.strip_prefix("Bearer ").map(str::trim).map(String::from));
                let ctx = match (&*decoding_key, token) {
                    (Some(key), Some(t)) => Context {
                        auth: Some(validate_jwt(&t, key).map_err(warp::reject::custom)?),
                        ..base_ctx
                    },
                    (Some(_), None) => return Err(warp::reject::custom(AuthError)),
                    (None, _) => base_ctx,
                };
                Ok::<_, warp::reject::Rejection>(ctx)
            }
        },
    );

    let schema = Arc::new(schema);

    let routes = (warp::post()
        .and(warp::path("graphql"))
        .and(juniper_warp::make_graphql_filter(
            schema.clone(),
            context_extractor.clone(),
        )))
    .or(
        warp::path("subscriptions").and(juniper_warp::subscriptions::make_ws_filter(
            schema,
            move |variables: juniper::Variables| {
                let base_ctx = context.clone();
                let decoding_key = Arc::clone(&decoding_key);
                async move {
                    let auth_token = variables
                        .get("authToken")
                        .and_then(|v| v.convert::<String>().ok());

                    let ctx = match (&*decoding_key, auth_token) {
                        (Some(key), Some(token)) => Context {
                            auth: Some(validate_jwt(&token, key)?),
                            ..base_ctx
                        },
                        (Some(_), None) => return Err(AuthError),
                        (None, _) => base_ctx,
                    };

                    Ok::<_, AuthError>(ConnectionConfig::new(ctx))
                }
            },
        )),
    )
    .or(warp::get()
        .and(warp::path("graphiql"))
        .and(juniper_warp::graphiql_filter(
            "/graphql",
            Some("/subscriptions"),
        )));

    let listen_address = SocketAddr::new(bind_address, port);
    tracing::info!("Listening on {listen_address}");
    warp::serve(routes).run(listen_address).await;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    use super::{
        bind_address_or_default, database_password_source, validate_auth_config, Config,
        DatabasePasswordSource,
    };
    use clap::Parser;

    #[test]
    fn unauthenticated_server_requires_explicit_opt_in() {
        let config = Config::try_parse_from(["graphql-cli"]).expect("defaults should parse");
        assert_eq!(config.allow_unauthenticated, None);

        let error = validate_auth_config(None, false).unwrap_err();
        assert!(error.to_string().contains("JWT authentication is required"));
    }

    #[test]
    fn jwt_key_allows_server_startup() {
        validate_auth_config(Some("public.pem"), false).unwrap();
    }

    #[test]
    fn allow_unauthenticated_flag_allows_server_startup() {
        let config = Config::try_parse_from(["graphql-cli", "--allow-unauthenticated"])
            .expect("flag should parse");

        assert_eq!(config.allow_unauthenticated, Some(true));
        validate_auth_config(None, config.allow_unauthenticated.unwrap_or_default()).unwrap();
    }

    #[test]
    fn database_password_source_is_required() {
        let error = database_password_source(None, false, false).unwrap_err();
        assert!(error
            .to_string()
            .contains("exactly one database password option is required"));
    }

    #[test]
    fn database_password_options_select_the_expected_source() {
        assert_eq!(
            database_password_source(Some("password.txt"), false, false).unwrap(),
            DatabasePasswordSource::File("password.txt")
        );
        assert_eq!(
            database_password_source(None, true, false).unwrap(),
            DatabasePasswordSource::Stdin
        );
        assert_eq!(
            database_password_source(None, false, true).unwrap(),
            DatabasePasswordSource::Unencrypted
        );
    }

    #[test]
    fn database_password_options_are_mutually_exclusive() {
        assert!(Config::try_parse_from([
            "graphql-cli",
            "--db-password-file",
            "password.txt",
            "--db-password-stdin",
        ])
        .is_err());
        assert!(database_password_source(Some("password.txt"), true, false).is_err());
    }

    #[test]
    fn bind_address_defaults_to_loopback_and_can_be_overridden() {
        assert_eq!(
            bind_address_or_default(None),
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        );

        let config = Config::try_parse_from(["graphql-cli", "--bind-address", "::"])
            .expect("IPv6 bind address should parse");
        assert_eq!(config.bind_address, Some(IpAddr::V6(Ipv6Addr::UNSPECIFIED)));
    }
}
