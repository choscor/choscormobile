use crate::provider::{Fill, random};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt::{self, Debug, Formatter};
use ml_kem::{Decapsulate as _, KeyExport as _, ml_kem_768};
use p256::elliptic_curve::sec1::ToSec1Point as _;
use rustls::crypto::{ActiveKeyExchange, GetRandomFailed, SharedSecret, SupportedKxGroup};
use rustls::{Error, NamedGroup, PeerMisbehaved};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

const X25519_BYTES: usize = 32;
const ENCAPSULATION_KEY_BYTES: usize = 1184;
const CIPHERTEXT_BYTES: usize = 1088;
const TRIES_FOR_SCALAR: usize = 8;

pub struct X25519(pub Fill);
pub struct P256(pub Fill);
pub struct X25519MlKem768(pub Fill);

struct X25519Share {
    secret: StaticSecret,
    public: PublicKey,
}

struct P256Share {
    secret: p256::SecretKey,
    public: Vec<u8>,
}

struct HybridShare {
    lattice: ml_kem_768::DecapsulationKey,
    curve: X25519Share,
    public: Vec<u8>,
}

const INVALID: Error = Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare);

impl X25519Share {
    fn start(fill: Fill) -> Result<Self, GetRandomFailed> {
        let secret = StaticSecret::from(*random::<X25519_BYTES>(fill)?);
        let public = PublicKey::from(&secret);
        Ok(Self { secret, public })
    }

    fn agree(&self, theirs: &[u8]) -> Result<[u8; X25519_BYTES], Error> {
        let theirs: [u8; X25519_BYTES] = theirs.try_into().map_err(|_| INVALID)?;
        let shared = self.secret.diffie_hellman(&PublicKey::from(theirs));
        if shared.was_contributory() {
            Ok(shared.to_bytes())
        } else {
            Err(INVALID)
        }
    }
}

impl SupportedKxGroup for X25519 {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        Ok(Box::new(X25519Share::start(self.0)?))
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

impl ActiveKeyExchange for X25519Share {
    fn complete(self: Box<Self>, theirs: &[u8]) -> Result<SharedSecret, Error> {
        Ok(SharedSecret::from(&Zeroizing::new(self.agree(theirs)?)[..]))
    }

    fn pub_key(&self) -> &[u8] {
        self.public.as_bytes()
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

impl SupportedKxGroup for P256 {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        for _ in 0..TRIES_FOR_SCALAR {
            let scalar = random::<32>(self.0)?;
            if let Ok(secret) = p256::SecretKey::from_slice(&scalar[..]) {
                let public = secret.public_key().to_sec1_point(false).as_bytes().to_vec();
                return Ok(Box::new(P256Share { secret, public }));
            }
        }
        Err(GetRandomFailed.into())
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::secp256r1
    }
}

impl ActiveKeyExchange for P256Share {
    fn complete(self: Box<Self>, theirs: &[u8]) -> Result<SharedSecret, Error> {
        if theirs.len() != self.public.len() {
            return Err(INVALID);
        }
        let theirs = p256::PublicKey::from_sec1_bytes(theirs).map_err(|_| INVALID)?;
        let shared =
            p256::ecdh::diffie_hellman(self.secret.to_nonzero_scalar(), theirs.as_affine());
        Ok(SharedSecret::from(&shared.raw_secret_bytes()[..]))
    }

    fn pub_key(&self) -> &[u8] {
        &self.public
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::secp256r1
    }
}

impl SupportedKxGroup for X25519MlKem768 {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let seed = random::<64>(self.0)?;
        let lattice = ml_kem_768::DecapsulationKey::from_seed((*seed).into());
        let curve = X25519Share::start(self.0)?;
        let mut public = Vec::with_capacity(ENCAPSULATION_KEY_BYTES + X25519_BYTES);
        public.extend_from_slice(&lattice.encapsulation_key().to_bytes());
        public.extend_from_slice(curve.public.as_bytes());
        Ok(Box::new(HybridShare {
            lattice,
            curve,
            public,
        }))
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

impl ActiveKeyExchange for HybridShare {
    fn complete(self: Box<Self>, theirs: &[u8]) -> Result<SharedSecret, Error> {
        let (ciphertext, curve) = theirs.split_at_checked(CIPHERTEXT_BYTES).ok_or(INVALID)?;
        let ciphertext = ciphertext.try_into().map_err(|_| INVALID)?;
        let mut both = Zeroizing::new([0; 2 * X25519_BYTES]);
        both[X25519_BYTES..].copy_from_slice(&self.curve.agree(curve)?);
        both[..X25519_BYTES].copy_from_slice(&self.lattice.decapsulate(&ciphertext));
        Ok(SharedSecret::from(&both[..]))
    }

    fn hybrid_component(&self) -> Option<(NamedGroup, &[u8])> {
        Some((NamedGroup::X25519, self.curve.public.as_bytes()))
    }

    fn complete_hybrid_component(self: Box<Self>, theirs: &[u8]) -> Result<SharedSecret, Error> {
        Box::new(self.curve).complete(theirs)
    }

    fn pub_key(&self) -> &[u8] {
        &self.public
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

impl Debug for X25519 {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("X25519")
    }
}

impl Debug for P256 {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("P256")
    }
}

impl Debug for X25519MlKem768 {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("X25519MlKem768")
    }
}

#[cfg(test)]
mod tests {
    use super::{CIPHERTEXT_BYTES, INVALID, P256, X25519, X25519_BYTES, X25519MlKem768};
    use alloc::vec;
    use alloc::vec::Vec;
    use rustls::crypto::SupportedKxGroup;

    fn sevens(bytes: &mut [u8]) -> bool {
        bytes.fill(7);
        true
    }

    fn refuses(group: &dyn SupportedKxGroup, theirs: &[u8]) -> bool {
        let share = group.start().unwrap();
        share
            .complete(theirs)
            .is_err_and(|problem| problem == INVALID)
    }

    #[test]
    fn a_share_that_makes_the_secret_known_to_all_is_refused() {
        let mut one = [0; X25519_BYTES];
        assert!(refuses(&X25519(sevens), &one));
        one[0] = 1;
        assert!(refuses(&X25519(sevens), &one));
        let hybrid = vec![0; CIPHERTEXT_BYTES + X25519_BYTES];
        assert!(refuses(&X25519MlKem768(sevens), &hybrid));
    }

    #[test]
    fn shares_of_the_wrong_length_or_off_the_curve_are_refused() {
        let nine: Vec<u8> = vec![9; 2000];
        let groups: [(&dyn SupportedKxGroup, usize); 3] = [
            (&X25519(sevens), 32),
            (&P256(sevens), 65),
            (&X25519MlKem768(sevens), 1120),
        ];
        for (group, right) in groups {
            for length in [0, 1, 31, 33, 64, 66, 1088, 1119, 1121, 2000] {
                assert!(length == right || refuses(group, &nine[..length]));
            }
        }
        let mut point = P256(sevens).start().unwrap().pub_key().to_vec();
        point[40] ^= 1;
        assert!(refuses(&P256(sevens), &point));
        let halved = [&[2], &point[1..33]].concat();
        assert!(refuses(&P256(sevens), &halved));
    }

    #[test]
    fn without_random_numbers_there_is_no_exchange() {
        let groups: [&dyn SupportedKxGroup; 3] = [
            &X25519(|_| false),
            &P256(|_| false),
            &X25519MlKem768(|_| false),
        ];
        for group in groups {
            assert!(group.start().is_err());
        }
    }
}
