use aes_gcm::{Aes128Gcm, Aes256Gcm};
use alloc::boxed::Box;
use chacha20poly1305::aead::{AeadInOut, KeyInit, KeySizeUser};
use chacha20poly1305::{ChaCha20Poly1305, Tag};
use core::marker::PhantomData;
use rustls::crypto::cipher::{
    AeadKey, InboundOpaqueMessage, InboundPlainMessage, Iv, MessageDecrypter, MessageEncrypter,
    Nonce, OutboundOpaqueMessage, OutboundPlainMessage, PrefixedPayload, Tls13AeadAlgorithm,
    UnsupportedOperationError, make_tls13_aad,
};
use rustls::{ConnectionTrafficSecrets, ContentType, Error, ProtocolVersion};

const TAG_BYTES: usize = 16;

pub struct Seal<Cipher>(PhantomData<fn() -> Cipher>);

pub static CHACHA20_POLY1305: Seal<ChaCha20Poly1305> = Seal(PhantomData);
pub static AES_128_GCM: Seal<Aes128Gcm> = Seal(PhantomData);
pub static AES_256_GCM: Seal<Aes256Gcm> = Seal(PhantomData);

pub trait Sealing: KeyInit + Send + Sync + 'static {
    fn seal(&self, nonce: [u8; 12], about: &[u8], bytes: &mut [u8]) -> Option<[u8; TAG_BYTES]>;
    fn open(&self, nonce: [u8; 12], about: &[u8], bytes: &mut [u8], tag: [u8; TAG_BYTES]) -> bool;
}

impl<Cipher> Sealing for Cipher
where
    Cipher: AeadInOut<NonceSize = aes_gcm::aead::consts::U12, TagSize = aes_gcm::aead::consts::U16>
        + KeyInit
        + Send
        + Sync
        + 'static,
{
    fn seal(&self, nonce: [u8; 12], about: &[u8], bytes: &mut [u8]) -> Option<[u8; TAG_BYTES]> {
        let tag = self.encrypt_inout_detached(&nonce.into(), about, bytes.into());
        tag.ok().map(Into::into)
    }

    fn open(&self, nonce: [u8; 12], about: &[u8], bytes: &mut [u8], tag: [u8; TAG_BYTES]) -> bool {
        let tag = Tag::from(tag);
        self.decrypt_inout_detached(&nonce.into(), about, bytes.into(), &tag)
            .is_ok()
    }
}

struct Sealer<Cipher> {
    cipher: Cipher,
    iv: Iv,
}

impl<Cipher: Sealing> Seal<Cipher> {
    fn sealer(key: &AeadKey, iv: Iv) -> Sealer<Cipher> {
        let cipher = Cipher::new_from_slice(key.as_ref()).expect("rustls asks for key_len first");
        Sealer { cipher, iv }
    }
}

impl<Cipher: Sealing> Tls13AeadAlgorithm for Seal<Cipher> {
    fn encrypter(&self, key: AeadKey, iv: Iv) -> Box<dyn MessageEncrypter> {
        Box::new(Self::sealer(&key, iv))
    }

    fn decrypter(&self, key: AeadKey, iv: Iv) -> Box<dyn MessageDecrypter> {
        Box::new(Self::sealer(&key, iv))
    }

    fn key_len(&self) -> usize {
        <Cipher as KeySizeUser>::key_size()
    }

    fn extract_keys(
        &self,
        _: AeadKey,
        _: Iv,
    ) -> Result<ConnectionTrafficSecrets, UnsupportedOperationError> {
        Err(UnsupportedOperationError)
    }
}

impl<Cipher: Sealing> MessageEncrypter for Sealer<Cipher> {
    fn encrypt(
        &mut self,
        message: OutboundPlainMessage<'_>,
        number: u64,
    ) -> Result<OutboundOpaqueMessage, Error> {
        let total = self.encrypted_payload_len(message.payload.len());
        let mut payload = PrefixedPayload::with_capacity(total);
        payload.extend_from_chunks(&message.payload);
        payload.extend_from_slice(&message.typ.to_array());
        let nonce = Nonce::new(&self.iv, number).0;
        let tag = self
            .cipher
            .seal(nonce, &make_tls13_aad(total), payload.as_mut())
            .ok_or(Error::EncryptError)?;
        payload.extend_from_slice(&tag);
        Ok(OutboundOpaqueMessage::new(
            ContentType::ApplicationData,
            ProtocolVersion::TLSv1_2,
            payload,
        ))
    }

    fn encrypted_payload_len(&self, payload: usize) -> usize {
        payload + 1 + TAG_BYTES
    }
}

impl<Cipher: Sealing> MessageDecrypter for Sealer<Cipher> {
    fn decrypt<'a>(
        &mut self,
        mut message: InboundOpaqueMessage<'a>,
        number: u64,
    ) -> Result<InboundPlainMessage<'a>, Error> {
        let payload = &mut message.payload;
        let total = payload.len();
        let (sealed, tag) = payload
            .split_last_chunk_mut::<TAG_BYTES>()
            .ok_or(Error::DecryptError)?;
        let length = sealed.len();
        let nonce = Nonce::new(&self.iv, number).0;
        let is_right = self
            .cipher
            .open(nonce, &make_tls13_aad(total), sealed, *tag);
        if !is_right {
            return Err(Error::DecryptError);
        }
        payload.truncate(length);
        message.into_tls13_unpadded_message()
    }
}

#[cfg(test)]
mod tests {
    use super::{AES_128_GCM, AES_256_GCM, CHACHA20_POLY1305, Seal, Sealing};
    use alloc::vec::Vec;

    const ABOUT: &[u8] = b"about";

    fn opens<Cipher: Sealing>(_: &Seal<Cipher>) {
        let keys = [1, 2].map(|byte| {
            let key = [byte; 32];
            Cipher::new_from_slice(&key[..Cipher::key_size()]).unwrap()
        });
        let mut sealed: Vec<u8> = (0..200).collect();
        let tag = keys[0].seal([3; 12], ABOUT, &mut sealed).unwrap();
        let tries = |key: &Cipher, nonce: u8, about: &[u8], sealed: &[u8], tag: [u8; 16]| {
            let mut bytes = sealed.to_vec();
            let is_right = key.open([nonce; 12], about, &mut bytes, tag);
            is_right.then_some(bytes)
        };
        let right = tries(&keys[0], 3, ABOUT, &sealed, tag).unwrap();
        assert!(right.iter().copied().eq(0..200));
        assert_eq!(tries(&keys[1], 3, ABOUT, &sealed, tag), None);
        assert_eq!(tries(&keys[0], 4, ABOUT, &sealed, tag), None);
        assert_eq!(tries(&keys[0], 3, b"other", &sealed, tag), None);
        for place in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[place] ^= 0x80;
            assert_eq!(tries(&keys[0], 3, ABOUT, &changed, tag), None);
        }
        for place in 0..tag.len() {
            let mut changed = tag;
            changed[place] ^= 1;
            assert_eq!(tries(&keys[0], 3, ABOUT, &sealed, changed), None);
        }
    }

    #[test]
    fn only_untouched_bytes_open() {
        opens(&CHACHA20_POLY1305);
        opens(&AES_128_GCM);
        opens(&AES_256_GCM);
    }
}
