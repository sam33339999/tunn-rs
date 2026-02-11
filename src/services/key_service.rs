use rand::RngCore;
use ssh_key::{HashAlg, PublicKey};

use crate::AppResult;

pub struct KeyService;

impl KeyService {
    pub fn generate_secret_token() -> String {
        let mut rng = rand::thread_rng();
        let mut bytes = [0_u8; 32];
        rng.fill_bytes(&mut bytes);
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn compute_fingerprint(public_key: &str) -> AppResult<String> {
        let public_key = PublicKey::from_openssh(public_key)
            .map_err(|err| anyhow::anyhow!("invalid SSH public key: {err}"))?;

        Ok(public_key.fingerprint(HashAlg::Sha256).to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use ssh_key::{Algorithm, LineEnding, PrivateKey, rand_core::OsRng};

    use super::KeyService;

    #[test]
    fn test_secret_token_length() {
        let token = KeyService::generate_secret_token();
        assert_eq!(token.len(), 64);
        assert!(token.chars().all(|ch| ch.is_ascii_hexdigit()));
    }

    #[test]
    fn test_secret_token_entropy() {
        let tokens: HashSet<String> = (0..1000)
            .map(|_| KeyService::generate_secret_token())
            .collect();
        assert_eq!(tokens.len(), 1000);
    }

    #[test]
    fn test_fingerprint_format() {
        let mut rng = OsRng;
        let private_key =
            PrivateKey::random(&mut rng, Algorithm::Ed25519).expect("keypair should be generated");
        let public_key = private_key
            .public_key()
            .to_openssh()
            .expect("public key should be encoded");

        let fingerprint =
            KeyService::compute_fingerprint(&public_key).expect("fingerprint should be computed");
        assert!(fingerprint.starts_with("SHA256:"));
    }

    #[test]
    fn test_fingerprint_deterministic() {
        let mut rng = OsRng;
        let mut private_key =
            PrivateKey::random(&mut rng, Algorithm::Ed25519).expect("keypair should be generated");
        private_key.set_comment("test");
        let _private_pem = private_key
            .to_openssh(LineEnding::LF)
            .expect("private key should be encoded");
        let public_key = private_key
            .public_key()
            .to_openssh()
            .expect("public key should be encoded");

        let first =
            KeyService::compute_fingerprint(&public_key).expect("fingerprint should be computed");
        let second =
            KeyService::compute_fingerprint(&public_key).expect("fingerprint should be computed");
        assert_eq!(first, second);
    }
}
