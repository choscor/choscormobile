use choscormobile_package::{About, Package, Saved, pack};

fn sample() -> Package {
    Package {
        about: About::new("Dogs", "heart", "#C98A12").and_then(|about| about.in_vietnamese("Chó")),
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
        "about:name",
        "about:size",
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

#[test]
fn the_words_about_an_app_are_read_on_their_own() {
    let packed = sample().pack();
    assert!(sample().about.is_some());
    assert_eq!(About::read(&packed), sample().about);
    let start = packed.windows(8).position(|part| part == b"picture:");
    let start = start.expect("picture") + "picture:dog".len();
    for length in 0..packed.len() {
        let found = About::read(&packed[..length]);
        assert_eq!(found.is_some(), length >= start, "{length}");
    }
    let mut damaged = packed.clone();
    for place in 0..start {
        for value in [0, 1, 0x7F, 0xFF] {
            damaged[place] = value;
            if let Some(about) = About::read(&damaged) {
                let plain = About::new(about.name(), about.icon(), about.color());
                let again = plain.and_then(|plain| match about.vietnamese() {
                    "" => Some(plain),
                    name => plain.in_vietnamese(name),
                });
                assert_eq!(again, Some(about));
            }
        }
        damaged[place] = packed[place];
    }
    let about = &packed[..start - "picture:dog".len() - 4];
    let extra = pack(&Saved::from([("about:size".to_owned(), b"x".to_vec())]));
    assert_eq!(About::read(&[about, &extra].concat()), None);
    let plain = Package {
        about: None,
        ..sample()
    };
    assert_eq!(About::read(&plain.pack()), None);
    assert_eq!(Package::unpack(&plain.pack()), Some(plain));
}

#[test]
fn refuses_a_wrong_vietnamese_name() {
    let entry =
        |name: &str, text: &str| pack(&Saved::from([(name.to_owned(), text.as_bytes().to_vec())]));
    let start = [
        entry("about:color", "#C98A12"),
        entry("about:icon", "heart"),
        entry("about:name", "Dogs"),
    ]
    .concat();
    let main = entry("source:app", "return 1");
    let found = |parts: &[&[u8]]| About::read(&parts.concat());
    let dog = entry("about:name:vi", "Chó");
    let about = found(&[&start, &dog, &main]).expect("about");
    assert_eq!((about.name(), about.vietnamese()), ("Dogs", "Chó"));
    assert_eq!(found(&[&start, &dog, &dog, &main]), None);
    assert_eq!(found(&[&dog, &start, &main]), None);
    assert_eq!(
        found(&[&start, &entry("about:name:fr", "Chiens"), &main]),
        None
    );
    for name in ["", " a", "a\tb", "ếếếếếếếếếếếếếếếếếếếếếếếếế"]
    {
        assert_eq!(found(&[&start, &entry("about:name:vi", name), &main]), None);
    }
}

#[test]
fn refuses_wrong_words_about_an_app() {
    let longest = "ế".repeat(24);
    assert!(About::new(&longest, "add", "#00ffAA").is_some());
    for (name, icon, color) in [
        ("", "add", "#000000"),
        (" a", "add", "#000000"),
        ("a\n", "add", "#000000"),
        ("a\tb", "add", "#000000"),
        ("ếếếếếếếếếếếếếếếếếếếếếếếếế", "add", "#000000"),
        ("a", "nothing", "#000000"),
        ("a", "add", "000000"),
        ("a", "add", "#00000"),
        ("a", "add", "#00000g"),
        ("a", "add", "#0000é"),
    ] {
        assert!(About::new(name, icon, color).is_none(), "{name:?}");
        let parts: [(&str, &[u8]); 4] = [
            ("about:name", name.as_bytes()),
            ("about:icon", icon.as_bytes()),
            ("about:color", color.as_bytes()),
            ("source:app", b"return 1"),
        ];
        assert!(read(&parts).is_none());
        assert!(read(&parts[1..]).is_none());
    }
}
