use choscormobile_package::{About, Distrust, Package, SIGNED_BYTES, Secret, Signed, sign};

fn secret(number: u8) -> Secret {
    Secret::from_bytes(&[number; 48])
}

#[test]
fn a_signed_package_names_its_maker() {
    let contents = b"what the app holds";
    let file = sign(contents, &secret(1)).expect("signed");
    assert_eq!(file.len(), SIGNED_BYTES + contents.len());
    let opened = Signed::open(&file).expect("opened");
    assert_eq!(opened.contents, contents);
    assert_eq!(opened.maker, secret(1).maker());
    assert_ne!(opened.maker, secret(2).maker());
}

#[test]
fn nothing_can_be_changed_or_cut_off() {
    let file = sign(b"app", &secret(1)).expect("signed");
    for place in (0..file.len())
        .step_by(37)
        .chain(file.len() - 3..file.len())
    {
        let mut changed = file.clone();
        changed[place] ^= 4;
        let expected = if place < 8 {
            Distrust::Unsigned
        } else {
            Distrust::Changed
        };
        assert_eq!(Signed::open(&changed), Err(expected), "{place}");
        assert!(Signed::open(&file[..place]).is_err());
    }
    let longer = [&file[..], b"s"].concat();
    assert_eq!(Signed::open(&longer), Err(Distrust::Changed));
    let other = sign(b"app", &secret(2)).expect("signed");
    let mixed = [&other[..40], &file[40..]].concat();
    assert_eq!(Signed::open(&mixed), Err(Distrust::Changed));
}

#[test]
fn a_package_that_nobody_signed_is_named() {
    let package = Package {
        main: "return 1".to_owned(),
        ..Package::default()
    };
    assert_eq!(Signed::open(&package.pack()), Err(Distrust::Unsigned));
    assert_eq!(Signed::open(&[]), Err(Distrust::Unsigned));
}

#[test]
fn versions_are_whole_numbers_written_one_way() {
    let about = || About::new("Dogs", "heart", "#C98A12").expect("about");
    assert_eq!(about().version(), 1);
    for (text, expected) in [
        ("1", Some(1)),
        ("42", Some(42)),
        ("4294967295", Some(u32::MAX)),
        ("4294967296", None),
        ("0", None),
        ("01", None),
        ("+2", None),
        ("-1", None),
        ("1.2", None),
        ("", None),
    ] {
        let found = about().with_version(text);
        assert_eq!(found.as_ref().map(About::version), expected, "{text}");
        let Some(found) = found else { continue };
        let package = Package {
            about: Some(found.clone()),
            main: "return 1".to_owned(),
            ..Package::default()
        };
        assert_eq!(About::read(&package.pack()), Some(found));
        assert_eq!(Package::unpack(&package.pack()), Some(package));
    }
}
