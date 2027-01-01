use choscormobile_startup::{
    BYTES_BEFORE_SYSTEM, MAKER_BYTES, Maker, Refusal, SECRET_BYTES, Secret, sign, trusted,
};

const SYSTEM: &[u8] = b"a whole system";

fn signed() -> (Vec<u8>, Maker) {
    let secret = Secret::from_bytes(&[7; SECRET_BYTES]);
    let image = sign(SYSTEM, &secret).expect("an image");
    (image, secret.maker())
}

#[test]
fn only_an_unchanged_image_of_the_right_maker_is_trusted() {
    let (image, maker) = signed();
    assert_eq!(image.len(), BYTES_BEFORE_SYSTEM + SYSTEM.len());
    assert_eq!(trusted(&image, &maker), Ok(SYSTEM));
    let other = Secret::from_bytes(&[8; SECRET_BYTES]).maker();
    assert_eq!(trusted(&image, &other), Err(Refusal::Changed));
    let nobody = Maker::from_bytes(&[0; MAKER_BYTES]);
    assert_eq!(trusted(&image, &nobody), Err(Refusal::Changed));
}

#[test]
fn a_change_anywhere_is_noticed() {
    let (image, maker) = signed();
    let places = (0..image.len()).step_by(97);
    for place in places.chain(BYTES_BEFORE_SYSTEM - 1..image.len()) {
        let mut changed = image.clone();
        changed[place] ^= 1;
        assert!(trusted(&changed, &maker).is_err(), "byte {place}");
    }
}

#[test]
fn a_shorter_or_longer_image_is_refused() {
    let (image, maker) = signed();
    for length in [0, 7, 8, 9, BYTES_BEFORE_SYSTEM, image.len() - 1] {
        assert!(trusted(&image[..length], &maker).is_err(), "{length} bytes");
    }
    let longer = [&image[..], &[0]].concat();
    assert_eq!(trusted(&longer, &maker), Err(Refusal::Changed));
}
