//! Random secrets, and the hashes that are stored in their place.

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// 256 random bits.
pub fn bytes() -> worker::Result<[u8; 32]> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|error| worker::Error::RustError(error.to_string()))?;
    Ok(bytes)
}

/// A new secret that cannot be guessed, as 43 letters, digits, `-` and `_`.
pub fn random() -> worker::Result<String> {
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes()?))
}

/// The SHA-256 hash of a secret, in the same letters. It is fast to compute, which is safe
/// because the secrets are long and random.
pub fn hash(secret: &str) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(secret))
}

#[cfg(test)]
mod tests {
    use super::hash;

    #[test]
    fn the_hash_is_what_discord_expects() {
        // The example in RFC 7636, appendix B.
        assert_eq!(
            hash("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
