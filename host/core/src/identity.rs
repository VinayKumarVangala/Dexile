//! The host's long-lived TLS key. Clients recognise the host by its public key.

use std::{fs, path::Path, sync::Arc};

use dexile_platform::Platform;
use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256, PublicKeyData};
use rustls::{
    ServerConfig,
    pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
};

use crate::{HostError, crypto, store::write_atomically};

pub struct Identity {
    pub fingerprint: [u8; 32],
    pub tls: Arc<ServerConfig>,
}

impl Identity {
    /// Loads the key, or creates it on first run. A key that exists but cannot
    /// be read is an error: replacing it would look like an attack to clients.
    pub fn load_or_create(folder: &Path, platform: &dyn Platform) -> Result<Self, HostError> {
        let path = folder.join("identity.key");
        let key = if path.exists() {
            let secret = platform.unprotect(&fs::read(&path)?)?;
            KeyPair::try_from(secret).map_err(|_| HostError::Identity)?
        } else {
            let key =
                KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|_| HostError::Identity)?;
            write_atomically(&path, &platform.protect(&key.serialize_der())?)?;
            key
        };
        let certificate = CertificateParams::new(vec!["dexile.local".to_owned()])
            .and_then(|params| params.self_signed(&key))
            .map_err(|_| HostError::Identity)?;

        // Ring needs no extra build tools. Its lack of post-quantum key exchange is acceptable here.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut tls = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .and_then(|builder| {
                builder.with_no_client_auth().with_single_cert(
                    vec![certificate.der().clone()],
                    PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
                )
            })
            .map_err(|_| HostError::Identity)?;
        tls.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Self {
            fingerprint: crypto::sha256(&[&key.subject_public_key_info()]),
            tls: Arc::new(tls),
        })
    }
}
