use choscormobile_catalog::{App, Catalog, FIRST_INSTALLED, MOST_INSTALLED, Refusal};

fn app(name: &str, vietnamese: &str) -> App {
    App {
        name: name.to_owned(),
        vietnamese: vietnamese.to_owned(),
        icon: "star".to_owned(),
        color: "#3F8F6B".to_owned(),
    }
}

fn built_in() -> Vec<App> {
    vec![app("Clock", "Đồng hồ"), app("Messages", "Tin nhắn")]
}

fn letters(mut number: usize) -> String {
    let mut name = "App ".to_owned();
    for _ in 0..3 {
        name.push(char::from(b"acdefghjkz"[number % 10]));
        number /= 10;
    }
    name
}

#[test]
fn a_look_alike_is_refused() {
    let mut catalog = Catalog::new(built_in());
    for name in [
        "Clock",
        "clock",
        "CLOCK",
        "C l o c k",
        "C1ock",
        "Ciock",
        "Cl0ck",
        "Clóck",
        "Clock!",
        "Messaqes ",
        "Message5",
        "ĐỒNG HỒ",
        "Dong ho",
        "D0ng-h0",
        "Tin nhan",
        "Tln nhắn",
    ] {
        assert!(catalog.install(app(name, "")).is_err(), "{name}");
        assert!(catalog.install(app("Other", name)).is_err(), "{name}");
    }
    for name in [
        "Сlock",
        "Ϲlock",
        "Clo\u{200B}ck",
        "Clock\u{301}",
        "",
        " ",
        "...",
        "a\tb",
        "a\nb",
    ] {
        assert_eq!(
            catalog.install(app(name, "")),
            Err(Refusal::BadName),
            "{name}"
        );
    }
    assert_eq!(
        catalog.install(app(&"a".repeat(25), "")),
        Err(Refusal::BadName)
    );
    assert_eq!(
        catalog.install(app("Nhạc của tôi", "")),
        Ok(FIRST_INSTALLED)
    );
    assert_eq!(
        catalog.install(app("Nhac cua toi", "")),
        Err(Refusal::NameTaken)
    );
}

#[test]
fn a_number_is_never_used_again() {
    let mut catalog = Catalog::new(built_in());
    let mut newest = FIRST_INSTALLED - 1;
    for round in 0..500 {
        let number = catalog.install(app(&letters(round), "")).unwrap();
        assert!(number > newest);
        newest = number;
        if round % 6 > 0 {
            assert!(catalog.remove(number));
            assert!(!catalog.remove(number));
        }
        if round % 7 == 0 {
            let first = catalog.apps().nth(2).map(|(number, _)| number);
            first.map(|first| catalog.remove(first));
        }
        catalog = Catalog::unpack(built_in(), &catalog.pack()).unwrap();
    }
    assert!(
        !catalog.remove(0) && !catalog.remove(1),
        "built-in apps stay"
    );
}

#[test]
fn the_list_has_an_end() {
    let mut catalog = Catalog::new(built_in());
    for round in 0..MOST_INSTALLED {
        catalog.install(app(&letters(round), "")).unwrap();
    }
    assert_eq!(catalog.install(app("One more", "")), Err(Refusal::Full));
    assert_eq!(catalog.apps().count(), MOST_INSTALLED + 2);
}

#[test]
fn damaged_bytes_give_no_list() {
    let mut catalog = Catalog::new(built_in());
    catalog.install(app("Music", "Nhạc")).unwrap();
    catalog.install(app("Radio", "")).unwrap();
    let bytes = catalog.pack();
    assert_eq!(Catalog::unpack(built_in(), &bytes), Some(catalog));
    for length in 0..bytes.len() {
        let cut = Catalog::unpack(built_in(), &bytes[..length]);
        assert!(cut.is_none_or(|cut| cut.pack() == bytes[..length]));
    }
    for place in 0..bytes.len() {
        for value in 0..=u8::MAX {
            let mut changed = bytes.clone();
            changed[place] = value;
            let found = Catalog::unpack(built_in(), &changed);
            assert!(found.is_none_or(|found| found.pack() == changed));
        }
    }
}
