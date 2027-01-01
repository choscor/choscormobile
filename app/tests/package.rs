use choscormobile_app::{Package, Saved, pack};

fn sample() -> Package {
    Package {
        main: "return 1".to_owned(),
        modules: vec![
            ("parts/row".to_owned(), "return 2".to_owned()),
            ("words".to_owned(), "return 3".to_owned()),
        ],
        pictures: vec![("dog".to_owned(), vec![9; 300])],
    }
}

fn read(parts: &[(&str, &[u8])]) -> Option<Package> {
    let parts: Saved = parts
        .iter()
        .map(|(name, bytes)| ((*name).to_owned(), bytes.to_vec()))
        .collect();
    Package::unpack(&pack(&parts))
}

#[test]
fn a_package_comes_back_whole() {
    let packed = sample().pack();
    assert_eq!(Package::unpack(&packed), Some(sample()));
    for length in 0..packed.len() {
        let cut = Package::unpack(&packed[..length]);
        assert!(cut.is_none_or(|cut| cut != sample() && cut.pack() == packed[..length]));
    }
}

#[test]
fn refuses_what_a_package_must_not_hold() {
    let main: (&str, &[u8]) = ("source:app", b"return 1");
    assert!(read(&[main]).is_some());
    assert!(read(&[]).is_none());
    for name in [
        "code:app",
        "source:@choscormobile/ui",
        "source:other",
        "source:app/",
        "source:app/../secret",
        "source:app//a",
        "source:app/a\n",
        "picture:",
        "about",
    ] {
        assert!(read(&[main, (name, b"x")]).is_none(), "{name}");
    }
    assert!(read(&[("source:app", b"\xff")]).is_none());
}

#[test]
fn refuses_entries_twice_or_out_of_order() {
    let entry = |name: &str| pack(&Saved::from([(name.to_owned(), b"x".to_vec())]));
    let (main, module) = (entry("source:app"), entry("source:app/a"));
    assert!(Package::unpack(&[main.clone(), module.clone()].concat()).is_some());
    assert!(Package::unpack(&[module, main.clone()].concat()).is_none());
    assert!(Package::unpack(&[main.clone(), main].concat()).is_none());
}

#[test]
fn refuses_too_much_source() {
    let mut package = sample();
    package.main = " ".repeat(1 << 20);
    assert!(Package::unpack(&package.pack()).is_none());
    package = sample();
    let many = 0..257;
    package.modules = many
        .map(|name| (format!("m{name:03}"), String::new()))
        .collect();
    assert!(Package::unpack(&package.pack()).is_none());
}
