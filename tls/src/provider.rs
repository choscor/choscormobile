use crate::exchange::{P256, X25519, X25519MlKem768};
use crate::hash::{Sha256Hash, Sha256Hmac, Sha384Hash, Sha384Hmac};
use crate::seal::{AES_128_GCM, AES_256_GCM, CHACHA20_POLY1305};
use crate::signature::ALGORITHMS;
use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec;
use core::fmt::{self, Debug, Formatter};
use rustls::crypto::tls13::HkdfUsingHmac;
use rustls::crypto::{
    CipherSuiteCommon, CryptoProvider, GetRandomFailed, KeyProvider, SecureRandom,
};
use rustls::pki_types::PrivateKeyDer;
use rustls::sign::SigningKey;
use rustls::{CipherSuite, Error, SupportedCipherSuite, Tls13CipherSuite};
use zeroize::Zeroizing;

pub type Fill = fn(&mut [u8]) -> bool;

const MOST_MESSAGES_PER_KEY: u64 = 1 << 24;

struct Random(Fill);

#[derive(Debug)]
struct NoKeys;

static CHACHA20: Tls13CipherSuite = Tls13CipherSuite {
    common: CipherSuiteCommon {
        suite: CipherSuite::TLS13_CHACHA20_POLY1305_SHA256,
        hash_provider: &Sha256Hash,
        confidentiality_limit: u64::MAX,
    },
    hkdf_provider: &HkdfUsingHmac(&Sha256Hmac),
    aead_alg: &CHACHA20_POLY1305,
    quic: None,
};
static AES_128: Tls13CipherSuite = Tls13CipherSuite {
    common: CipherSuiteCommon {
        suite: CipherSuite::TLS13_AES_128_GCM_SHA256,
        hash_provider: &Sha256Hash,
        confidentiality_limit: MOST_MESSAGES_PER_KEY,
    },
    hkdf_provider: &HkdfUsingHmac(&Sha256Hmac),
    aead_alg: &AES_128_GCM,
    quic: None,
};
static AES_256: Tls13CipherSuite = Tls13CipherSuite {
    common: CipherSuiteCommon {
        suite: CipherSuite::TLS13_AES_256_GCM_SHA384,
        hash_provider: &Sha384Hash,
        confidentiality_limit: MOST_MESSAGES_PER_KEY,
    },
    hkdf_provider: &HkdfUsingHmac(&Sha384Hmac),
    aead_alg: &AES_256_GCM,
    quic: None,
};

pub fn provider(fill: Fill) -> CryptoProvider {
    CryptoProvider {
        cipher_suites: vec![
            SupportedCipherSuite::Tls13(&CHACHA20),
            SupportedCipherSuite::Tls13(&AES_128),
            SupportedCipherSuite::Tls13(&AES_256),
        ],
        kx_groups: vec![
            Box::leak(Box::new(X25519MlKem768(fill))),
            Box::leak(Box::new(X25519(fill))),
            Box::leak(Box::new(P256(fill))),
        ],
        signature_verification_algorithms: ALGORITHMS,
        secure_random: Box::leak(Box::new(Random(fill))),
        key_provider: &NoKeys,
    }
}

pub fn random<const COUNT: usize>(fill: Fill) -> Result<Zeroizing<[u8; COUNT]>, GetRandomFailed> {
    let mut bytes = Zeroizing::new([0; COUNT]);
    if fill(&mut bytes[..]) {
        Ok(bytes)
    } else {
        Err(GetRandomFailed)
    }
}

impl SecureRandom for Random {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), GetRandomFailed> {
        if (self.0)(bytes) {
            Ok(())
        } else {
            Err(GetRandomFailed)
        }
    }
}

impl Debug for Random {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Random")
    }
}

impl KeyProvider for NoKeys {
    fn load_private_key(&self, _: PrivateKeyDer<'static>) -> Result<Arc<dyn SigningKey>, Error> {
        Err(Error::General("the phone has no keys of its own".into()))
    }
}
