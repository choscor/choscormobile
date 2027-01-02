use p256::ecdsa::signature::hazmat::PrehashVerifier as _;
use rsa::BoxedUint;
use rsa::{Pkcs1v15Sign, Pss, PublicKey};
use rustls::SignatureScheme;
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{
    AlgorithmIdentifier, InvalidSignature, SignatureVerificationAlgorithm, alg_id,
};
use sha2::digest::const_oid::AssociatedOid;
use sha2::{Digest, Sha256, Sha384, Sha512};

const SMALLEST_RSA_KEY: usize = 2048;
const LARGEST_RSA_KEY: usize = 4096;
const SEQUENCE: u8 = 0x30;
const INTEGER: u8 = 0x02;

type Check = fn(&[u8], &[u8], &[u8]) -> Option<()>;

#[derive(Debug)]
struct Algorithm {
    key: AlgorithmIdentifier,
    signature: AlgorithmIdentifier,
    check: Check,
}

impl SignatureVerificationAlgorithm for Algorithm {
    fn verify_signature(
        &self,
        public_key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), InvalidSignature> {
        (self.check)(public_key, message, signature).ok_or(InvalidSignature)
    }

    fn public_key_alg_id(&self) -> AlgorithmIdentifier {
        self.key
    }

    fn signature_alg_id(&self) -> AlgorithmIdentifier {
        self.signature
    }
}

const fn algorithm(
    key: AlgorithmIdentifier,
    signature: AlgorithmIdentifier,
    check: Check,
) -> Algorithm {
    Algorithm {
        key,
        signature,
        check,
    }
}

static P256_SHA256: Algorithm = algorithm(alg_id::ECDSA_P256, alg_id::ECDSA_SHA256, p256::<Sha256>);
static P256_SHA384: Algorithm = algorithm(alg_id::ECDSA_P256, alg_id::ECDSA_SHA384, p256::<Sha384>);
static P384_SHA256: Algorithm = algorithm(alg_id::ECDSA_P384, alg_id::ECDSA_SHA256, p384::<Sha256>);
static P384_SHA384: Algorithm = algorithm(alg_id::ECDSA_P384, alg_id::ECDSA_SHA384, p384::<Sha384>);
static ED25519: Algorithm = algorithm(alg_id::ED25519, alg_id::ED25519, ed25519);
static PKCS1_SHA256: Algorithm = algorithm(
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PKCS1_SHA256,
    pkcs1::<Sha256>,
);
static PKCS1_SHA384: Algorithm = algorithm(
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PKCS1_SHA384,
    pkcs1::<Sha384>,
);
static PKCS1_SHA512: Algorithm = algorithm(
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PKCS1_SHA512,
    pkcs1::<Sha512>,
);
static PSS_SHA256: Algorithm = algorithm(
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PSS_SHA256,
    pss::<Sha256>,
);
static PSS_SHA384: Algorithm = algorithm(
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PSS_SHA384,
    pss::<Sha384>,
);
static PSS_SHA512: Algorithm = algorithm(
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PSS_SHA512,
    pss::<Sha512>,
);

pub static ALGORITHMS: WebPkiSupportedAlgorithms = WebPkiSupportedAlgorithms {
    all: &[
        &P256_SHA256,
        &P256_SHA384,
        &P384_SHA256,
        &P384_SHA384,
        &ED25519,
        &PKCS1_SHA256,
        &PKCS1_SHA384,
        &PKCS1_SHA512,
        &PSS_SHA256,
        &PSS_SHA384,
        &PSS_SHA512,
    ],
    mapping: &[
        (SignatureScheme::ECDSA_NISTP256_SHA256, &[&P256_SHA256]),
        (SignatureScheme::ECDSA_NISTP384_SHA384, &[&P384_SHA384]),
        (SignatureScheme::ED25519, &[&ED25519]),
        (SignatureScheme::RSA_PSS_SHA256, &[&PSS_SHA256]),
        (SignatureScheme::RSA_PSS_SHA384, &[&PSS_SHA384]),
        (SignatureScheme::RSA_PSS_SHA512, &[&PSS_SHA512]),
        (SignatureScheme::RSA_PKCS1_SHA256, &[&PKCS1_SHA256]),
        (SignatureScheme::RSA_PKCS1_SHA384, &[&PKCS1_SHA384]),
        (SignatureScheme::RSA_PKCS1_SHA512, &[&PKCS1_SHA512]),
    ],
};

fn p256<D: Digest>(key: &[u8], message: &[u8], signature: &[u8]) -> Option<()> {
    let key = p256::ecdsa::VerifyingKey::from_sec1_bytes(key).ok()?;
    let signature = p256::ecdsa::Signature::from_der(signature).ok()?;
    key.verify_prehash(&D::digest(message), &signature).ok()
}

fn p384<D: Digest>(key: &[u8], message: &[u8], signature: &[u8]) -> Option<()> {
    let key = p384::ecdsa::VerifyingKey::from_sec1_bytes(key).ok()?;
    let signature = p384::ecdsa::Signature::from_der(signature).ok()?;
    key.verify_prehash(&D::digest(message), &signature).ok()
}

fn ed25519(key: &[u8], message: &[u8], signature: &[u8]) -> Option<()> {
    let key = ed25519_dalek::VerifyingKey::from_bytes(key.try_into().ok()?).ok()?;
    let signature = ed25519_dalek::Signature::from_slice(signature).ok()?;
    key.verify_strict(message, &signature).ok()
}

fn pkcs1<D: Digest + AssociatedOid>(key: &[u8], message: &[u8], signature: &[u8]) -> Option<()> {
    let scheme = Pkcs1v15Sign::new::<D>();
    rsa_key(key)?
        .verify(scheme, &D::digest(message), signature)
        .ok()
}

fn pss<D>(key: &[u8], message: &[u8], signature: &[u8]) -> Option<()>
where
    D: Digest + sha2::digest::FixedOutputReset,
{
    let scheme = Pss::<D>::new_with_salt(<D as Digest>::output_size());
    rsa_key(key)?
        .verify(scheme, &<D as Digest>::digest(message), signature)
        .ok()
}

fn rsa_key(encoded: &[u8]) -> Option<PublicKey> {
    let (numbers, []) = element(SEQUENCE, encoded)? else {
        return None;
    };
    let (modulus, rest) = number(numbers)?;
    let (exponent, []) = number(rest)? else {
        return None;
    };
    let (modulus, exponent) = (whole(modulus)?, whole(exponent)?);
    let sizes = SMALLEST_RSA_KEY..=LARGEST_RSA_KEY;
    PublicKey::new_with_size_limits(modulus, exponent, sizes).ok()
}

fn whole(digits: &[u8]) -> Option<BoxedUint> {
    let bits = u32::try_from(digits.len() * 8).ok()?;
    BoxedUint::from_be_slice(digits, bits).ok()
}

fn number(encoded: &[u8]) -> Option<(&[u8], &[u8])> {
    let (digits, rest) = element(INTEGER, encoded)?;
    match digits {
        [0, digits @ ..] if digits.first().is_some_and(|digit| *digit >= 0x80) => {
            Some((digits, rest))
        }
        [1..0x80, ..] => Some((digits, rest)),
        _ => None,
    }
}

fn element(kind: u8, encoded: &[u8]) -> Option<(&[u8], &[u8])> {
    let (found, rest) = encoded.split_first()?;
    let (first, rest) = rest.split_first()?;
    let (length, rest, smallest) = match first {
        0..=0x7F => (usize::from(*first), rest, 0),
        0x81 => {
            let (length, rest) = rest.split_first()?;
            (usize::from(*length), rest, 0x80)
        }
        0x82 => {
            let (length, rest) = rest.split_first_chunk()?;
            (usize::from(u16::from_be_bytes(*length)), rest, 0x100)
        }
        _ => return None,
    };
    if *found != kind || length < smallest {
        return None;
    }
    rest.split_at_checked(length)
}

#[cfg(test)]
mod tests {
    use super::{INTEGER, SEQUENCE, rsa_key};
    use alloc::vec;
    use alloc::vec::Vec;

    fn encoded(kind: u8, contents: &[u8]) -> Vec<u8> {
        let [high, low] = u16::try_from(contents.len()).unwrap().to_be_bytes();
        let length = match contents.len() {
            0..=0x7F => vec![low],
            0x80..=0xFF => vec![0x81, low],
            _ => vec![0x82, high, low],
        };
        [vec![kind], length, contents.to_vec()].concat()
    }

    fn key(modulus: &[u8], exponent: &[u8]) -> Vec<u8> {
        let numbers = [encoded(INTEGER, modulus), encoded(INTEGER, exponent)];
        encoded(SEQUENCE, &numbers.concat())
    }

    fn modulus(bits: usize) -> Vec<u8> {
        [vec![0], vec![0xC1; bits / 8]].concat()
    }

    #[test]
    fn only_rsa_keys_of_a_safe_size_and_a_plain_form_are_used() {
        let usual = [1, 0, 1];
        for bits in [2048, 3072, 4096] {
            assert!(rsa_key(&key(&modulus(bits), &usual)).is_some(), "{bits}");
        }
        for bits in [512, 1024, 2040, 4104, 8192] {
            assert!(rsa_key(&key(&modulus(bits), &usual)).is_none(), "{bits}");
        }
        for exponent in [&[][..], &[0], &[1], &[2], &[0, 3], &[1, 0, 0], &[0x80, 1]] {
            assert!(rsa_key(&key(&modulus(2048), exponent)).is_none());
        }
        let good = key(&modulus(2048), &usual);
        assert!(rsa_key(&[&good[..], &[0]].concat()).is_none());
        for length in 0..good.len() {
            assert!(rsa_key(&good[..length]).is_none());
        }
        let negative = key(&modulus(2048)[1..], &usual);
        assert!(rsa_key(&negative).is_none());
        let short = encoded(
            SEQUENCE,
            &[encoded(INTEGER, &modulus(2048)), vec![INTEGER, 0x81, 1, 3]].concat(),
        );
        assert!(rsa_key(&short).is_none());
    }
}
