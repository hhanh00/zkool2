use anyhow::Result;
use crate::with_context_sync;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;
use rand::rngs::SysRng;
use rand_core::Rng as _;
use rand_core::UnwrapErr;
use zcash_keys::keys::{UnifiedFullViewingKey, UnifiedIncomingViewingKey};
use zcash_protocol::consensus::Parameters as _;

use crate::{
    api::coin::Coin,
    key::{is_valid_sapling_key, is_valid_transparent_key},
};

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn generate_seed() -> Result<String> {
    with_context_sync("Cannot generate a seed phrase", || {
        let mut entropy = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut entropy);
        let m = bip39::Mnemonic::from_entropy(&entropy)?;
        Ok(m.to_string())
    })
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_valid_phrase(phrase: &str) -> bool {
    crate::key::is_valid_phrase(phrase)
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_valid_fvk(fvk: &str, c: &Coin) -> bool {
    crate::key::is_valid_ufvk(&c.network(), fvk)
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_valid_key(key: &str, c: &Coin) -> bool {
    let network = &c.network();

    if crate::key::is_valid_phrase(key) {
        return true;
    }

    if is_valid_transparent_key(key) {
        return true;
    }

    if is_valid_sapling_key(network, key) {
        return true;
    }

    if crate::key::is_valid_ufvk(network, key) || crate::key::is_valid_uivk(network, key) {
        return true;
    }

    if crate::key::is_valid_transparent_address(network, key) {
        return true;
    }

    false
}

/// Whether `address` can be paid from the wallet's network: it parses, it
/// is for this network and it is not Sprout (#1542). The same test the
/// OpenAlias resolver applies to a published address.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_valid_address(address: &str, c: &Coin) -> bool {
    crate::openalias::validate_zcash_address(address, c.network().network_type())
}

/// Whether the only receiver of `address` is a post-quantum one (ZIP 273).
/// It is paid with a transparent output, so it takes no memo.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_post_quantum_address(address: &str, c: &Coin) -> bool {
    crate::openalias::is_post_quantum_only(address, c.network().network_type())
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_valid_transparent_address(address: &str, c: &Coin) -> bool {
    crate::key::is_valid_transparent_address(&c.network(), address)
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn is_tex_address(address: &str, c: &Coin) -> bool {
    let Some(address) = zcash_keys::address::Address::decode(&c.network(), address) else {
        return false;
    };
    let is_tex = match address {
        zcash_keys::address::Address::Tex(_) => true,
        _ => false,
    };
    is_tex
}

#[cfg_attr(feature = "flutter", frb(sync))]
pub fn get_key_pools(key: &str, c: &Coin) -> Result<u8> {
    with_context_sync("Cannot read the key", || {
        let network = &c.network();

        if crate::key::is_valid_phrase(key) {
            return Ok(7);
        }

        if is_valid_transparent_key(key) {
            return Ok(1);
        }

        if is_valid_sapling_key(network, key) {
            return Ok(2);
        }

        if crate::key::is_valid_ufvk(network, key) {
            let mut pools = 0;
            let ufvk = UnifiedFullViewingKey::decode(network, key)
                .map_err(|_| anyhow::anyhow!("Invalid UFVK"))?;
            if ufvk.p2pkh().is_some() {
                pools |= 1;
            }
            if ufvk.sapling().is_some() {
                pools |= 2;
            }
            if ufvk.orchard().is_some() {
                pools |= 4;
            }
            return Ok(pools);
        }

        if crate::key::is_valid_uivk(network, key) {
            let uivk = UnifiedIncomingViewingKey::decode(network, key)
                .map_err(|_| anyhow::anyhow!("Invalid UIVK"))?;
            let mut pools = 0;
            if uivk.has_transparent() {
                pools |= 1;
            }
            if uivk.has_sapling() {
                pools |= 2;
            }
            if uivk.has_orchard() {
                pools |= 4;
            }
            return Ok(pools);
        }

        Ok(0)
    })
}
