use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::frost::driver::Driver;
use crate::graphql::jwt::Claims;
use crate::{
    api::{coin::Coin, voting_drive::VotingDrive},
    graphql::query::{new_tx_loader, TxLoader},
};
use juniper::{FieldError, IntoFieldError, ScalarValue};

pub mod data;
pub mod frost;
pub mod jwt;
pub mod mutation;
pub mod query;
pub mod swaps;
pub mod subs;
pub mod voting;

/// What a resolver returns. `?` on an anyhow error goes through
/// [`GqlError`], so the message keeps the whole context chain.
pub type GqlResult<T> = Result<T, GqlError>;

/// A resolver's error. juniper's own conversion takes any `Display` error
/// and keeps `to_string()`, which for an anyhow error is only the outermost
/// context: "prepare payment" without the "Not enough spendable funds"
/// under it. This one formats an anyhow error with `{:#}`, the chain on
/// one line ("prepare payment: Not enough spendable funds: ..."), without
/// the backtrace.
#[derive(Debug)]
pub struct GqlError(FieldError);

impl GqlError {
    /// An error with this message and no extensions.
    pub fn new(message: impl std::fmt::Display) -> Self {
        Self(FieldError::new(message, juniper::Value::Null))
    }

    pub fn message(&self) -> &str {
        self.0.message()
    }
}

impl From<anyhow::Error> for GqlError {
    fn from(e: anyhow::Error) -> Self {
        Self::new(format!("{e:#}"))
    }
}

/// The other errors a resolver meets with `?` keep juniper's message, their
/// `to_string()`. Each type is listed: a blanket impl over `std::error::Error`
/// would overlap the anyhow one, since anyhow may one day implement it.
macro_rules! gql_error_from_display {
    ($($t:ty),* $(,)?) => {
        $(impl From<$t> for GqlError {
            fn from(e: $t) -> Self {
                Self::new(e)
            }
        })*
    };
}

gql_error_from_display!(
    &str,
    String,
    sqlx::Error,
    std::num::ParseIntError,
    std::num::TryFromIntError,
    hex::FromHexError,
    bincode::error::EncodeError,
    bincode::error::DecodeError,
);

impl From<FieldError> for GqlError {
    fn from(e: FieldError) -> Self {
        Self(e)
    }
}

impl<S: ScalarValue> IntoFieldError<S> for GqlError {
    fn into_field_error(self) -> FieldError<S> {
        self.0.map_scalar_value()
    }
}

#[derive(Clone)]
pub struct Context {
    pub coin: Coin,
    pub auth: Option<Claims>,
    pub tx_loader: TxLoader,
    /// The one task that advances DKG and signing; see `frost::driver`.
    pub driver: Driver,
    /// The submission runs this server started, by round id and account:
    /// two accounts can take part in the same round, each with its own
    /// run. A stopped run stays until the next submission, so
    /// `votingSubmissionStatus` can read how it ended; the sidecar answers
    /// for it afterwards.
    pub voting_drives: Arc<tokio::sync::Mutex<HashMap<(String, u32), VotingDrive>>>,
    /// FROST and DKG are offered. A server with token authentication is
    /// multi-tenant, and a FROST session is wallet-wide, so it refuses
    /// them (#1529); the single-operator server keeps them.
    pub frost_enabled: bool,
}

impl Context {
    /// Build the server's context and start its protocol driver, which
    /// polls the chain tip at the same cadence as the app's block watcher.
    /// Needs a tokio runtime.
    pub fn new(coin: Coin) -> Self {
        let pool = coin.get_pool().unwrap();
        let driver = Driver::start(coin.clone(), Duration::from_secs(10), ());
        Self {
            coin,
            tx_loader: new_tx_loader(pool),
            auth: None,
            driver,
            voting_drives: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            frost_enabled: true,
        }
    }
}

impl juniper::Context for Context {}

/// Seconds since the epoch, as a JWT's `exp` counts them.
pub(crate) fn now() -> usize {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as usize)
        .unwrap_or(0)
}

/// The token's claims are checked on every operation, expiry included: a
/// WebSocket presents its token once, at the handshake, and then outlives
/// it, so `exp` is enforced here rather than by the connection.
pub fn check_auth(context: &Context, id_account: i32, check_write: bool) -> GqlResult<()> {
    authorize(context.auth.as_ref(), id_account, check_write, now())
}

pub fn check_admin_auth(context: &Context) -> GqlResult<()> {
    authorize_admin(context.auth.as_ref(), now())
}

/// A signed GraphQL integer that does not fit the unsigned field it is
/// bound for; the caller names the field.
pub(crate) fn invalid_integer(name: &str) -> GqlError {
    GqlError::new(format!("Invalid {name}"))
}

fn authorize(auth: Option<&Claims>, id_account: i32, check_write: bool, now: usize) -> GqlResult<()> {
    if let Some(auth) = auth {
        unexpired(auth, now)?;
        if auth.sub == 0 {
            return Ok(()); // has admin rights
        }
        if auth.sub == id_account as u32 && (!check_write || auth.write) {
            return Ok(());
        }
        return Err(GqlError::new("Unauthorized"));
    }
    Ok(())
}

fn authorize_admin(auth: Option<&Claims>, now: usize) -> GqlResult<()> {
    if let Some(auth) = auth {
        unexpired(auth, now)?;
        if auth.sub != 0 {
            return Err(GqlError::new("Unauthorized"));
        }
    }
    Ok(())
}

/// Distinct from "Unauthorized": the client should re-authenticate, not
/// ask for less.
fn unexpired(auth: &Claims, now: usize) -> GqlResult<()> {
    if now >= auth.exp {
        return Err(GqlError::new("Token expired"));
    }
    Ok(())
}

#[cfg(test)]
mod auth_tests {
    use super::*;

    fn claims(sub: u32, write: bool, exp: usize) -> Claims {
        Claims { exp, sub, write }
    }

    fn message(r: GqlResult<()>) -> String {
        r.err().map(|e| e.message().to_string()).unwrap_or_default()
    }

    #[test]
    fn an_expired_token_is_refused_whatever_its_scope() {
        let admin = claims(0, true, 100);
        let writer = claims(7, true, 100);
        assert_eq!(message(authorize(Some(&admin), 7, true, 100)), "Token expired");
        assert_eq!(message(authorize(Some(&writer), 7, false, 101)), "Token expired");
        assert_eq!(message(authorize_admin(Some(&admin), 100)), "Token expired");
    }

    #[test]
    fn an_unexpired_token_keeps_its_scope() {
        let writer = claims(7, true, 100);
        let reader = claims(7, false, 100);
        assert!(authorize(Some(&writer), 7, true, 99).is_ok());
        assert!(authorize(Some(&reader), 7, false, 99).is_ok());
        assert_eq!(message(authorize(Some(&reader), 7, true, 99)), "Unauthorized");
        assert_eq!(message(authorize(Some(&reader), 8, false, 99)), "Unauthorized");
        assert!(authorize(Some(&claims(0, false, 100)), 8, true, 99).is_ok());
        assert_eq!(message(authorize_admin(Some(&reader), 99)), "Unauthorized");
    }

    #[test]
    fn without_a_token_everything_is_allowed_as_before() {
        assert!(authorize(None, 7, true, usize::MAX).is_ok());
        assert!(authorize_admin(None, usize::MAX).is_ok());
    }
}

#[cfg(test)]
mod gql_error_tests {
    use super::*;
    use anyhow::Context as _;

    fn fails() -> anyhow::Result<()> {
        Err(anyhow::anyhow!("Not enough spendable funds")).context("prepare payment")
    }

    fn resolver() -> GqlResult<()> {
        fails()?;
        Ok(())
    }

    #[test]
    fn an_anyhow_error_keeps_its_whole_context_chain() {
        // juniper's own conversion would keep only "prepare payment".
        let e = resolver().unwrap_err();
        assert_eq!(e.message(), "prepare payment: Not enough spendable funds");
    }

    #[test]
    fn other_errors_keep_their_message() {
        let parse = "x".parse::<u32>().unwrap_err();
        assert_eq!(GqlError::from(parse.clone()).message(), parse.to_string());
        assert_eq!(GqlError::from("Unauthorized").message(), "Unauthorized");
    }
}
