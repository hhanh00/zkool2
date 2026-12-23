use std::fmt;

use thiserror::Error;

use crate::pay::prepare::to_zec;

#[derive(Error, Debug)]
pub enum Error {
    #[error("InvalidPoolMask. Mask must have at least one pool")]
    InvalidPoolMask,
    /// The spendable notes cannot pay for this; the [`Shortfall`] says why,
    /// with amounts. In the FROST rounds this is a transient "the change we
    /// just spent has not been mined yet" condition, so it is a distinct
    /// variant the callers can recognize and treat as a wait rather than a
    /// hard failure.
    #[error("{0}")]
    NoFeasibleSelection(Box<Shortfall>),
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

/// Why a payment could not be funded: the first problem found, then the
/// funds that were left out before the notes were chosen, in the unit of
/// that problem (ZEC, or the asset it is short of).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortfall {
    pub lead: ShortfallLead,
    /// Each reason at most once, in the order the planner applies them.
    pub left_out: Vec<LeftOut>,
}

/// The problem a [`Shortfall`] leads with. Amounts are zatoshis, or the
/// asset's own units for [`ShortfallLead::Asset`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortfallLead {
    /// An asset payment is short of the asset itself.
    Asset {
        name: String,
        needed: u64,
        spendable: u64,
    },
    /// Short of ZEC: `amount` to send plus `fee`. The fee is 0 when the
    /// recipient pays it, and the amount is 0 when only the fee is paid in
    /// ZEC (an asset payment, a FROST message).
    Zec { amount: u64, fee: u64, spendable: u64 },
    /// The recipient pays the fee, and it is more than they are sent.
    FeeOverAmount { amount: u64, fee: u64 },
    /// Shielding: the address's transparent funds do not pay the fee.
    ShieldFee { amount: u64, fee: u64 },
}

/// Funds the planner did not offer to the note selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub reason: LeftOutReason,
    pub amount: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftOutReason {
    /// Locked by the user, or by a transaction not yet mined.
    Locked,
    /// In a pool outside the selected source pools.
    OtherPool,
    /// Too recent for the confirmations setting; the last of them is
    /// spendable within `blocks` blocks.
    Unconfirmed { blocks: u32 },
    /// Each worth less than the fee of spending it.
    Dust,
    /// Post-quantum coins, which cannot pay a TEX address (ZIP 320).
    PostQuantumTex,
}

impl LeftOutReason {
    /// The order the planner applies the filters in.
    pub fn rank(&self) -> u8 {
        match self {
            LeftOutReason::Locked => 0,
            LeftOutReason::OtherPool => 1,
            LeftOutReason::Unconfirmed { .. } => 2,
            LeftOutReason::Dust => 3,
            LeftOutReason::PostQuantumTex => 4,
        }
    }
}

impl Shortfall {
    /// The unit the amounts are given in, and how one is written.
    fn unit(&self) -> (&str, fn(u64) -> String) {
        match &self.lead {
            ShortfallLead::Asset { name, .. } => (name, |v| v.to_string()),
            _ => ("ZEC", to_zec),
        }
    }
}

impl fmt::Display for Shortfall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let z = to_zec;
        match &self.lead {
            ShortfallLead::Asset {
                name,
                needed,
                spendable,
            } => write!(f, "Not enough {name}: {needed} needed, {spendable} spendable.")?,
            ShortfallLead::Zec {
                amount: 0,
                fee,
                spendable,
            } => write!(
                f,
                "Not enough ZEC for the fee: {} ZEC needed, {} ZEC spendable.",
                z(*fee),
                z(*spendable)
            )?,
            ShortfallLead::Zec {
                amount,
                fee: 0,
                spendable,
            } => write!(
                f,
                "Not enough spendable funds: {} ZEC needed, {} ZEC spendable.",
                z(*amount),
                z(*spendable)
            )?,
            ShortfallLead::Zec {
                amount,
                fee,
                spendable,
            } => write!(
                f,
                "Not enough spendable funds: {} ZEC needed ({} + {} fee), {} ZEC spendable.",
                z(amount + fee),
                z(*amount),
                z(*fee),
                z(*spendable)
            )?,
            ShortfallLead::FeeOverAmount { fee, .. } => write!(
                f,
                "The fee ({} ZEC) is more than the amount sent, so the recipient cannot pay it.",
                z(*fee)
            )?,
            ShortfallLead::ShieldFee { amount, fee } => write!(
                f,
                "The transparent funds ({} ZEC) do not cover the shielding fee ({} ZEC).",
                z(*amount),
                z(*fee)
            )?,
        }
        let (unit, fmt_amount) = self.unit();
        for l in &self.left_out {
            let amount = fmt_amount(l.amount);
            match l.reason {
                LeftOutReason::Locked => write!(f, " {amount} {unit} is locked.")?,
                LeftOutReason::OtherPool => {
                    write!(f, " {amount} {unit} is in pools not selected to pay from.")?
                }
                LeftOutReason::Unconfirmed { blocks } => write!(
                    f,
                    " {amount} {unit} is awaiting confirmations (all spendable within {blocks} block{}).",
                    if blocks == 1 { "" } else { "s" }
                )?,
                LeftOutReason::Dust => write!(
                    f,
                    " {amount} {unit} is in notes worth less than the fee to spend them."
                )?,
                LeftOutReason::PostQuantumTex => write!(
                    f,
                    " {amount} {unit} is in post-quantum coins, which cannot pay a TEX address."
                )?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortfall_reads_as_the_reason_with_amounts() {
        let short = Shortfall {
            lead: ShortfallLead::Zec {
                amount: 49_990_000,
                fee: 10_000,
                spendable: 30_000_000,
            },
            left_out: vec![LeftOut {
                reason: LeftOutReason::Locked,
                amount: 40_000_000,
            }],
        };
        assert_eq!(
            short.to_string(),
            "Not enough spendable funds: 0.5 ZEC needed (0.4999 + 0.0001 fee), 0.3 ZEC spendable. 0.4 ZEC is locked."
        );

        let fee = Shortfall {
            lead: ShortfallLead::FeeOverAmount {
                amount: 10_000,
                fee: 20_000,
            },
            left_out: vec![],
        };
        assert_eq!(
            fee.to_string(),
            "The fee (0.0002 ZEC) is more than the amount sent, so the recipient cannot pay it."
        );
    }

    #[test]
    fn left_out_funds_read_in_the_unit_of_the_lead() {
        let short = Shortfall {
            lead: ShortfallLead::Asset {
                name: "USDZ".to_string(),
                needed: 10,
                spendable: 5,
            },
            left_out: vec![
                LeftOut {
                    reason: LeftOutReason::Unconfirmed { blocks: 1 },
                    amount: 2,
                },
                LeftOut {
                    reason: LeftOutReason::OtherPool,
                    amount: 3,
                },
            ],
        };
        assert_eq!(
            short.to_string(),
            "Not enough USDZ: 10 needed, 5 spendable. 2 USDZ is awaiting confirmations (all spendable within 1 block). 3 USDZ is in pools not selected to pay from."
        );
    }
}
