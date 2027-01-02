use alloc::boxed::Box;
use hmac::{KeyInit, Mac};
use rustls::crypto::hash::{Context, Hash, HashAlgorithm, Output};
use rustls::crypto::hmac::{Hmac, Key, Tag};
use sha2::{Digest, Sha256, Sha384};

pub struct Sha256Hash;
pub struct Sha384Hash;
pub struct Sha256Hmac;
pub struct Sha384Hmac;

struct Running<D>(D);
struct Keyed<M>(M);

impl Hash for Sha256Hash {
    fn start(&self) -> Box<dyn Context> {
        Box::new(Running(Sha256::new()))
    }

    fn hash(&self, data: &[u8]) -> Output {
        Output::new(&Sha256::digest(data))
    }

    fn output_len(&self) -> usize {
        Sha256::output_size()
    }

    fn algorithm(&self) -> HashAlgorithm {
        HashAlgorithm::SHA256
    }
}

impl Hash for Sha384Hash {
    fn start(&self) -> Box<dyn Context> {
        Box::new(Running(Sha384::new()))
    }

    fn hash(&self, data: &[u8]) -> Output {
        Output::new(&Sha384::digest(data))
    }

    fn output_len(&self) -> usize {
        Sha384::output_size()
    }

    fn algorithm(&self) -> HashAlgorithm {
        HashAlgorithm::SHA384
    }
}

impl<D: Digest + Clone + Send + Sync + 'static> Context for Running<D> {
    fn fork_finish(&self) -> Output {
        Output::new(&self.0.clone().finalize())
    }

    fn fork(&self) -> Box<dyn Context> {
        Box::new(Self(self.0.clone()))
    }

    fn finish(self: Box<Self>) -> Output {
        Output::new(&self.0.finalize())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
}

impl Hmac for Sha256Hmac {
    fn with_key(&self, key: &[u8]) -> Box<dyn Key> {
        keyed::<hmac::Hmac<Sha256>>(key)
    }

    fn hash_output_len(&self) -> usize {
        Sha256::output_size()
    }
}

impl Hmac for Sha384Hmac {
    fn with_key(&self, key: &[u8]) -> Box<dyn Key> {
        keyed::<hmac::Hmac<Sha384>>(key)
    }

    fn hash_output_len(&self) -> usize {
        Sha384::output_size()
    }
}

fn keyed<M: Mac + KeyInit + Clone + Send + Sync + 'static>(key: &[u8]) -> Box<dyn Key> {
    let keyed = <M as KeyInit>::new_from_slice(key).expect("HMAC takes keys of every length");
    Box::new(Keyed(keyed))
}

impl<M: Mac + Clone + Send + Sync> Key for Keyed<M> {
    fn sign_concat(&self, first: &[u8], middle: &[&[u8]], last: &[u8]) -> Tag {
        let mut code = self.0.clone();
        code.update(first);
        for part in middle {
            code.update(part);
        }
        code.update(last);
        Tag::new(&code.finalize().into_bytes())
    }

    fn tag_len(&self) -> usize {
        M::output_size()
    }
}
