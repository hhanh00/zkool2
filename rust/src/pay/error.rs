use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("InvalidPoolMask. Mask must have at least one pool")]
    InvalidPoolMask,
    #[error("Not enough funds, {0} more ZEC required")]
    NotEnoughFunds(String),
    /// No spendable notes could be selected. In the FROST rounds this is a
    /// transient "the change we just spent has not been mined yet" condition,
    /// so it is a distinct variant the callers can recognize and treat as a
    /// wait rather than a hard failure.
    #[error("No feasible note selection found")]
    NoFeasibleSelection,
    /// The notes would pay for this, but only by adding value to the Sapling
    /// pool, which ZIP 219 forbids from NU8. Waiting does not help, so it is
    /// not a [`Error::NoFeasibleSelection`].
    #[error("This payment would move ZEC into the Sapling pool, which the network no longer allows. A Sapling address can only be paid from Sapling funds: ask the recipient for an Ironwood or transparent address")]
    SaplingPoolClosed,
    /// The only receiver in the address is a post-quantum one (ZIP 273), and
    /// it cannot be used here for the reason given.
    #[error("This is a post-quantum address, which {0}")]
    PostQuantumAddress(&'static str),
    /// Paying this takes more post-quantum coins than one transaction may
    /// spend (the number given). Shielding them first, a batch at a time,
    /// lets the payment go through.
    #[error("This payment needs more than {0} post-quantum coins, more than one transaction can spend. Shield them first, then pay")]
    TooManyPostQuantumCoins(usize),
    #[error("No Signing Key")]
    NoSigningKey,
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
