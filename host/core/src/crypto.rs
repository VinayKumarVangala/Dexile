//! The constructions defined in `docs/architecture/protocol.md`.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
    digest, hmac,
    rand::{SecureRandom, SystemRandom},
    signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey},
};

/// Returned when the operating system cannot supply random data.
#[derive(Debug, thiserror::Error)]
#[error("secure random data is not available")]
pub struct RandomError;

pub fn random<const N: usize>() -> Result<[u8; N], RandomError> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| RandomError)?;
    Ok(bytes)
}

pub fn encode(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut context = digest::Context::new(&digest::SHA256);
    for part in parts {
        context.update(part);
    }
    let mut output = [0; 32];
    output.copy_from_slice(context.finish().as_ref());
    output
}

/// The values that bind a pairing or session to one host and one connection.
pub struct Binding<'a> {
    pub host: &'a [u8; 32],
    pub challenge: &'a [u8; 32],
}

impl Binding<'_> {
    fn message(&self, label: &[u8], subject: &[u8]) -> Vec<u8> {
        [label, self.host, self.challenge, subject].concat()
    }

    pub fn pairing_signature_ok(&self, key: &[u8; 65], signature: &[u8; 64]) -> bool {
        verify(key, &self.message(b"dexile-pair-v1\0", key), signature)
    }

    pub fn session_signature_ok(
        &self,
        key: &[u8; 65],
        device: &[u8; 16],
        signature: &[u8; 64],
    ) -> bool {
        verify(
            key,
            &self.message(b"dexile-session-v1\0", device),
            signature,
        )
    }

    pub fn token_proof_ok(&self, token: &[u8; 32], key: &[u8; 65], proof: &[u8; 32]) -> bool {
        let mac = hmac::Key::new(hmac::HMAC_SHA256, token);
        hmac::verify(&mac, &self.message(b"dexile-token-v1\0", key), proof).is_ok()
    }
}

fn verify(key: &[u8; 65], message: &[u8], signature: &[u8; 64]) -> bool {
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, key)
        .verify(message, signature)
        .is_ok()
}

pub fn commitment(host: &[u8; 32], key: &[u8; 65], host_nonce: &[u8; 32]) -> [u8; 32] {
    sha256(&[b"dexile-commit-v1\0", host, key, host_nonce])
}

/// The six digits that the user compares on both screens.
pub fn confirmation_code(
    host: &[u8; 32],
    key: &[u8; 65],
    client_nonce: &[u8; 32],
    host_nonce: &[u8; 32],
) -> String {
    let hash = sha256(&[b"dexile-code-v1\0", host, key, client_nonce, host_nonce]);
    let number = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]);
    format!("{:06}", number % 1_000_000)
}

/// Compares secrets without revealing where they differ.
pub fn secrets_equal(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter()
        .zip(b)
        .fold(0, |difference, (x, y)| difference | (x ^ y))
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn bytes<const N: usize>(value: &Value) -> [u8; N] {
        URL_SAFE_NO_PAD
            .decode(value.as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap()
    }

    #[test]
    fn matches_the_shared_vectors() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/examples/v1/crypto-vectors.json"
        );
        let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let e = &v["expected"];
        let host = bytes(&v["host_fingerprint"]);
        let key = bytes(&v["device_public_key"]);
        let challenge = bytes(&v["challenge"]);
        let device = bytes(&v["device_id"]);
        let (host_nonce, client_nonce) = (bytes(&v["host_nonce"]), bytes(&v["client_nonce"]));
        let binding = Binding {
            host: &host,
            challenge: &challenge,
        };

        assert_eq!(
            commitment(&host, &key, &host_nonce),
            bytes(&e["commitment"])
        );
        assert_eq!(
            confirmation_code(&host, &key, &client_nonce, &host_nonce),
            e["confirmation_code"].as_str().unwrap()
        );
        let pairing = bytes(&e["pairing_signature"]);
        let session = bytes(&e["session_signature"]);
        assert!(binding.pairing_signature_ok(&key, &pairing));
        assert!(!binding.pairing_signature_ok(&key, &session));
        assert!(binding.session_signature_ok(&key, &device, &session));
        assert!(!binding.session_signature_ok(&key, &[0; 16], &session));
        let token = bytes(&v["pairing_token"]);
        let proof = bytes(&e["token_proof"]);
        assert!(binding.token_proof_ok(&token, &key, &proof));
        assert!(!binding.token_proof_ok(&[0; 32], &key, &proof));
    }
}
