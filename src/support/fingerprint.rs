use sha2::{Digest, Sha256};

/// A hex SHA-256 digest, for storing or comparing secrets without keeping them (API tokens, session
/// IDs shown to the browser, password-hash fingerprints in a pending 2FA challenge).
pub fn sha256(value: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(value.as_ref()))
}
