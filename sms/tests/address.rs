use choscormobile_sms::address::{Address, Name};
use choscormobile_sms::outgoing::Outgoing;
use choscormobile_sms::transfer::Submit;

fn shown(written: &str) -> Option<String> {
    Address::parse(written).map(|address| address.to_string())
}

#[test]
fn every_way_to_write_a_vietnamese_number_is_the_same_number() {
    for written in [
        "0912345678",
        "0912 345 678",
        "091.234.5678",
        "+84912345678",
        "+84 912 345 678",
        "+84 (0) 912 345 678",
        "84912345678",
        "0084912345678",
    ] {
        assert_eq!(shown(written).as_deref(), Some("+84912345678"), "{written}");
    }
    assert_eq!(shown("024 3825 1234").as_deref(), Some("+842438251234"));
    assert_eq!(shown("0236 382 1234").as_deref(), Some("+842363821234"));
    assert_eq!(shown("010 1234 5678").as_deref(), Some("+841012345678"));
}

#[test]
fn service_numbers_and_foreign_numbers_stay_as_they_are() {
    for (written, expected) in [
        ("113", "113"),
        ("195", "195"),
        ("9029", "9029"),
        ("1900 1234", "19001234"),
        ("18001091", "18001091"),
        ("*101#", "*101#"),
        ("+1 202 555 0123", "+12025550123"),
        ("001 202 555 0123", "+12025550123"),
        ("84", "84"),
        ("0912", "0912"),
    ] {
        assert_eq!(shown(written).as_deref(), Some(expected), "{written}");
    }
}

#[test]
fn what_is_no_number_is_refused() {
    for written in [
        "",
        "+",
        "5",
        "+123",
        "+*1234567",
        "09l2345678",
        "0912345678a",
        "٠٩١٢٣٤٥٦٧٨",
    ] {
        assert_eq!(shown(written), None, "{written}");
    }
    assert_eq!(shown(&"1".repeat(21)), None);
}

#[test]
fn a_name_that_looks_like_a_number_is_not_that_number() {
    let name = Name::new("0912345678").unwrap();
    assert_ne!(Some(Address::Name(name)), Address::parse("0912345678"));
    assert_eq!(Name::new("VIETCOMBANK1"), None);
    assert_eq!(Name::new("Ngân"), None);
    assert_eq!(Name::new(""), None);
}

#[test]
fn addresses_arrive_as_they_were_sent() {
    let body = Outgoing::new("a").unwrap().bodies(0).next().unwrap();
    let names = ["A", "VPBank", "Viettel", "VIETTEL1", "Vietcombank"];
    let addresses = names
        .map(|name| Address::Name(Name::new(name).unwrap()))
        .into_iter()
        .chain(
            ["0912345678", "195", "*101#", "+12025550123"]
                .map(|number| Address::parse(number).unwrap()),
        );
    for to in addresses {
        let submit = Submit {
            reference: 7,
            to,
            wants_report: true,
            body,
        };
        assert_eq!(Submit::decode(submit.encode().octets()), Some(submit));
    }
}
