use choscormobile_startup::{
    BYTES_BEFORE_SYSTEM, Claim, MAKER_BYTES, Maker, Refusal, SECRET_BYTES, Secret, System, sign,
    trusted,
};

const AGE: u32 = 5;
const SYSTEM: System = System {
    age: AGE,
    version: 9,
    bytes: b"a whole system",
};

fn signed() -> (Vec<u8>, Maker) {
    let secret = Secret::from_bytes(&[7; SECRET_BYTES]);
    let image = sign(SYSTEM, &secret).expect("an image");
    (image, secret.maker())
}

#[test]
fn only_an_unchanged_image_of_the_right_maker_is_trusted() {
    let (image, maker) = signed();
    assert_eq!(image.len(), BYTES_BEFORE_SYSTEM + SYSTEM.bytes.len());
    assert_eq!(trusted(&image, &maker, AGE), Ok(SYSTEM));
    let claim = Claim::read(&image[..BYTES_BEFORE_SYSTEM]).expect("a claim");
    assert_eq!((claim.age, claim.version), (SYSTEM.age, SYSTEM.version));
    assert_eq!(claim.image_bytes(), image.len() as u64);
    let other = Secret::from_bytes(&[8; SECRET_BYTES]).maker();
    assert_eq!(trusted(&image, &other, AGE), Err(Refusal::Changed));
    let nobody = Maker::from_bytes(&[0; MAKER_BYTES]);
    assert_eq!(trusted(&image, &nobody, AGE), Err(Refusal::Changed));
}

#[test]
fn a_change_anywhere_is_noticed() {
    let (image, maker) = signed();
    let places = (0..image.len()).step_by(97);
    for place in places.chain(BYTES_BEFORE_SYSTEM - 12..image.len()) {
        let mut changed = image.clone();
        changed[place] ^= 1;
        assert!(trusted(&changed, &maker, AGE).is_err(), "byte {place}");
    }
}

#[test]
fn a_shorter_or_longer_image_is_refused() {
    let (image, maker) = signed();
    for length in 0..image.len() {
        assert!(
            trusted(&image[..length], &maker, AGE).is_err(),
            "{length} bytes"
        );
    }
    let longer = [&image[..], &[0]].concat();
    assert_eq!(trusted(&longer, &maker, AGE), Err(Refusal::Changed));
}

#[test]
fn an_older_system_is_refused_even_with_a_right_signature() {
    let (image, maker) = signed();
    for least_age in 0..=AGE {
        assert_eq!(trusted(&image, &maker, least_age), Ok(SYSTEM));
    }
    for least_age in [AGE + 1, u32::MAX] {
        assert_eq!(trusted(&image, &maker, least_age), Err(Refusal::Outdated));
    }
}
