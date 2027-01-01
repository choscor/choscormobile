use choscormobile_catalog::{
    App, Catalog, FIRST_INSTALLED, MOST_INSTALLED, Offer, Placed, Refusal, Spot,
};
use choscormobile_package::{About, MAKER_BYTES, Maker, Package, Secret, sign};

fn app(name: &str, vietnamese: &str) -> App {
    App {
        name: name.to_owned(),
        vietnamese: vietnamese.to_owned(),
        icon: "star".to_owned(),
        color: "#3F8F6B".to_owned(),
        version: 1,
        maker: Some(maker(1)),
    }
}

fn maker(number: u8) -> Maker {
    Maker::from_bytes(&[number; MAKER_BYTES])
}

fn version(version: u32, app: App) -> App {
    App { version, ..app }
}

fn by(number: u8, app: App) -> App {
    App {
        maker: Some(maker(number)),
        ..app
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
        Ok(Placed {
            number: FIRST_INSTALLED,
            spot: Spot::First,
            is_update: false
        })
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
        let number = catalog.install(app(&letters(round), "")).unwrap().number;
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

#[test]
fn only_the_same_maker_can_update_an_app() {
    let mut catalog = Catalog::new(built_in());
    catalog.install(app("Radio", "")).unwrap();
    let first = catalog.install(app("Music", "Nhạc")).unwrap();
    for (offered, refusal) in [
        (app("Music", "Nhạc"), Refusal::Old),
        (by(2, version(9, app("Music", "Nhạc"))), Refusal::NameTaken),
        (by(2, version(9, app("Mus1c", ""))), Refusal::NameTaken),
        (version(9, app("Mus1c", "")), Refusal::NameTaken),
        (version(9, app("Music", "Radi0")), Refusal::NameTaken),
        (version(9, app("Music", "Clock")), Refusal::NameTaken),
        (version(9, app("Clock", "")), Refusal::NameTaken),
        (
            App {
                maker: None,
                ..version(9, app("Music", ""))
            },
            Refusal::Unsigned,
        ),
    ] {
        let before = catalog.clone();
        assert_eq!(catalog.install(offered), Err(refusal));
        assert_eq!(catalog, before);
    }
    let mut spot = first.spot;
    for number in [3, 4, u32::MAX] {
        let offered = version(number, app("Music", "Âm nhạc"));
        assert_eq!(catalog.check(&offered), Ok(Some(first.number)));
        let placed = catalog.install(offered).unwrap();
        assert!(placed.is_update && placed.number == first.number);
        assert_ne!(placed.spot, spot);
        spot = placed.spot;
        assert_eq!(catalog.spot(first.number), Some(spot));
        assert_eq!(catalog.apps().count(), 4);
        assert_eq!(
            catalog.install(version(number, app("Music", ""))),
            Err(Refusal::Old)
        );
        catalog = Catalog::unpack(built_in(), &catalog.pack()).unwrap();
    }
    let next = catalog.install(app("Maps", "")).unwrap();
    assert_eq!(next.number, first.number + 1);
}

#[test]
fn a_full_list_still_takes_updates() {
    let mut catalog = Catalog::new(built_in());
    for round in 0..MOST_INSTALLED {
        catalog.install(app(&letters(round), "")).unwrap();
    }
    let update = version(2, app(&letters(0), ""));
    assert!(catalog.install(update).is_ok_and(|placed| placed.is_update));
}

#[test]
fn an_offer_says_who_made_it_or_why_it_is_refused() {
    let about = About::new("Music", "heart", "#C98A12").and_then(|about| about.with_version("2"));
    let package = Package {
        about,
        main: "return 1".to_owned(),
        ..Package::default()
    };
    let secret = Secret::from_bytes(&[3; 48]);
    let file = sign(&package.pack(), &secret).unwrap();
    let offer = Offer::read(&file);
    assert_eq!(offer.refusal, None);
    assert_eq!(offer.app.maker, Some(secret.maker()));
    assert_eq!(offer.app.version, 2);
    let mut catalog = Catalog::new(built_in());
    let old = App {
        version: 1,
        ..offer.app.clone()
    };
    let number = catalog.install(old).unwrap().number;
    let mut update = offer;
    update.compare(&catalog);
    assert_eq!((update.updates, update.refusal), (Some(number), None));
    let line = format!("offer\t{number}\t\theart\t#C98A12\tMusic\t\n");
    assert!(catalog.describe(Some(&update)).ends_with(&line));
    let plain = Offer::read(&package.pack());
    assert_eq!(plain.refusal, Some(Refusal::Unsigned));
    assert!(plain.app.name.is_empty());
    let mut changed = file;
    *changed.last_mut().unwrap() ^= 1;
    let changed = Offer::read(&changed);
    assert_eq!(changed.refusal, Some(Refusal::Damaged));
    assert!(changed.app.name.is_empty());
    let nameless = Package {
        about: None,
        ..package
    };
    let nameless = Offer::read(&sign(&nameless.pack(), &secret).unwrap());
    assert_eq!(nameless.refusal, Some(Refusal::Damaged));
}
