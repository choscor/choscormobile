use std::fmt::Write as _;

use choscormobile_signature::{SIGNATURE_BYTES, Secret, Sha256};

const CONTEXT: &str = "choscormobile app 1";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn secret() -> Secret {
    let mut bytes = [0; 48];
    for (value, byte) in (0..).zip(&mut bytes) {
        *byte = value;
    }
    Secret::from_bytes(&bytes)
}

#[test]
fn sha256_gives_the_published_answers() {
    let long = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    let million = "a".repeat(1_000_000);
    for (text, expected) in [
        (
            "",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            long,
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            &million,
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
        ),
    ] {
        assert_eq!(hex(&Sha256::of(&[text.as_bytes()])), expected);
        let (one, two) = text.split_at(text.len() / 3);
        let parts = [one.as_bytes(), two.as_bytes()];
        assert_eq!(hex(&Sha256::of(&parts)), expected);
    }
}

#[test]
fn a_key_matches_the_published_example() {
    let parts: [u128; 3] = [
        0x2F89_6D61_D9CD_9038_CA30_3394_FADA_A22A,
        0x24AC_5EC1_D86A_989C_A219_6C3C_8632_419C,
        0x1A05_A42F_E300_E87B_16AE_E116_CB2E_2363,
    ];
    let mut bytes = [0; 48];
    for (bytes, part) in bytes.as_chunks_mut().0.iter_mut().zip(parts) {
        *bytes = part.to_be_bytes();
    }
    assert_eq!(
        hex(&Secret::from_bytes(&bytes).maker().bytes()),
        "1a05a42fe300e87b16aee116cb2e236358e2c3e62632c9de03d08a535a0eb7e7"
    );
}

#[test]
fn signatures_match_another_program() {
    let secret = secret();
    assert_eq!(
        hex(&secret.maker().bytes()),
        "202122232425262728292a2b2c2d2e2f990ce6298792b128846a8e4a3a68954c"
    );
    for (context, message, expected) in [
        (
            "",
            "",
            "4ab4571baffaa314211ff751bc123c522c23150f566aa02bdda3a25fffe04fb4",
        ),
        (
            CONTEXT,
            "hello",
            "e757952944b172a9d833ac3321f71eaa45f614ec61c97e555b722ef23a72f247",
        ),
    ] {
        let signature = secret.sign(context, message.as_bytes()).expect("signature");
        assert_eq!(signature.len(), SIGNATURE_BYTES);
        assert_eq!(hex(&Sha256::of(&[&signature])), expected);
        let maker = secret.maker();
        assert!(maker.signed(context, message.as_bytes(), &signature));
    }
}

#[test]
fn a_changed_byte_anywhere_is_refused() {
    let secret = secret();
    let maker = secret.maker();
    let message = b"an app";
    let signature = secret.sign(CONTEXT, message).expect("signature");
    for place in (0..signature.len()).step_by(13) {
        let mut changed = signature.clone();
        changed[place] ^= 1 << (place % 8);
        assert!(!maker.signed(CONTEXT, message, &changed), "{place}");
    }
    for place in 0..32 {
        let mut bytes = maker.bytes();
        bytes[place] ^= 1;
        let other = choscormobile_signature::Maker::from_bytes(&bytes);
        assert!(!other.signed(CONTEXT, message, &signature), "{place}");
    }
    assert!(!maker.signed(CONTEXT, b"an app ", &signature));
    assert!(!maker.signed("choscormobile app 2", message, &signature));
    assert!(!maker.signed(CONTEXT, message, &signature[1..]));
    assert!(!maker.signed(CONTEXT, message, &signature[16..]));
    assert!(!maker.signed(CONTEXT, message, &[]));
    let longer = [&signature[..], &[0; 16]].concat();
    assert!(!maker.signed(CONTEXT, message, &longer));
    assert!(maker.signed(CONTEXT, message, &signature));
    assert!(secret.sign(&"c".repeat(256), message).is_none());
}
