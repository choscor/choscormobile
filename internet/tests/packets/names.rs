use crate::{bytes, vectors};
use choscormobile_internet::dns::{Answer, Family, Found, Question};
use choscormobile_internet::name::Name;
use core::net::IpAddr;

pub const NUMBER: u16 = 0x1234;
const ROOT_POINTER: [u8; 2] = [0xC0, 12];

pub fn question(family: Family) -> Question {
    Question {
        number: NUMBER,
        name: Name::from_text("www.example.vn").unwrap(),
        family,
    }
}

fn found(addresses: &[&str], seconds: u32) -> Answer {
    let mut places = [None; 4];
    for (place, text) in places.iter_mut().zip(addresses) {
        *place = text.parse::<IpAddr>().ok();
    }
    Answer::Found(Found {
        addresses: places,
        seconds,
    })
}

fn record(owner: &[u8], kind: u8, seconds: u8, value: &[u8]) -> Vec<u8> {
    let length = u8::try_from(value.len()).unwrap();
    [owner, &[0, kind, 0, 1, 0, 0, 0, seconds, 0, length], value].concat()
}

fn answer_with(records: &[Vec<u8>]) -> Vec<u8> {
    let mut message = bytes(vectors::NAME_QUESTION);
    message[2] = 0x81;
    message[3] = 0x80;
    message[7] = u8::try_from(records.len()).unwrap();
    message.extend(records.concat());
    message
}

#[test]
fn a_question_agrees_with_another_program() {
    let mut room = [0; 64];
    let used = question(Family::V4).encode(&mut room).unwrap();
    assert_eq!(room[..used], bytes(vectors::NAME_QUESTION));
}

#[test]
fn answers_of_another_program_are_read() {
    let read = |family, text| question(family).read_answer(&bytes(text));
    assert_eq!(
        read(Family::V4, vectors::NAME_ANSWER),
        Some(found(&["203.0.113.7", "203.0.113.8"], 60))
    );
    assert_eq!(
        read(Family::V6, vectors::NAME_ANSWER_V6),
        Some(found(&["2001:db8::7"], 60))
    );
    assert_eq!(
        read(Family::V4, vectors::NAME_UNKNOWN),
        Some(Answer::NoSuchName)
    );
    assert_eq!(read(Family::V6, vectors::NAME_ANSWER), None);
}

#[test]
fn an_answer_to_another_question_is_ignored() {
    let answer = bytes(vectors::NAME_ANSWER);
    for asked in [
        Question {
            number: NUMBER + 1,
            ..question(Family::V4)
        },
        Question {
            name: Name::from_text("www.example.com").unwrap(),
            ..question(Family::V4)
        },
    ] {
        assert_eq!(asked.read_answer(&answer), None);
    }
    let asked = question(Family::V4);
    assert_eq!(asked.read_answer(&bytes(vectors::NAME_QUESTION)), None);
}

#[test]
fn addresses_of_other_names_are_ignored() {
    let other = Name::from_text("bank.example.vn").unwrap();
    let records = [record(other.octets(), 1, 9, &[6, 6, 6, 6])];
    assert_eq!(
        question(Family::V4).read_answer(&answer_with(&records)),
        Some(Answer::NoAddress)
    );
}

#[test]
fn an_alias_is_followed_in_any_order() {
    let edge = Name::from_text("edge.example.net").unwrap();
    let address = record(edge.octets(), 1, 60, &[203, 0, 113, 7]);
    let alias = record(&ROOT_POINTER, 5, 30, edge.octets());
    for records in [
        [alias.clone(), address.clone()],
        [address.clone(), alias.clone()],
    ] {
        assert_eq!(
            question(Family::V4).read_answer(&answer_with(&records)),
            Some(found(&["203.0.113.7"], 30))
        );
    }
}

#[test]
fn names_that_never_end_are_given_up() {
    let asked = question(Family::V4);
    let alias_of_itself = record(&ROOT_POINTER, 5, 30, &ROOT_POINTER);
    assert_eq!(
        asked.read_answer(&answer_with(&[alias_of_itself])),
        Some(Answer::NoAddress)
    );
    let record_start = u8::try_from(bytes(vectors::NAME_QUESTION).len()).unwrap();
    for target in [record_start, record_start + 2] {
        let points_at_itself = record(&[0xC0, target], 1, 30, &[203, 0, 113, 7]);
        assert_eq!(
            asked.read_answer(&answer_with(&[points_at_itself])),
            Some(Answer::NoAddress)
        );
    }
}

#[test]
fn only_the_first_records_are_looked_at() {
    let filler = record(&ROOT_POINTER, 16, 9, b"text");
    let address = record(&ROOT_POINTER, 1, 9, &[203, 0, 113, 7]);
    for (fillers, expected) in [(31, found(&["203.0.113.7"], 9)), (32, Answer::NoAddress)] {
        let mut records = vec![filler.clone(); fillers];
        records.push(address.clone());
        assert_eq!(
            question(Family::V4).read_answer(&answer_with(&records)),
            Some(expected)
        );
    }
}

#[test]
fn an_address_of_the_wrong_size_is_ignored() {
    for size in [0, 3, 5, 16] {
        let records = [record(&ROOT_POINTER, 1, 9, &vec![9; size])];
        assert_eq!(
            question(Family::V4).read_answer(&answer_with(&records)),
            Some(Answer::NoAddress)
        );
    }
}

#[test]
fn only_names_of_hosts_are_asked_for() {
    let longest_label = "a".repeat(63);
    let longest = [longest_label.as_str(); 3].join(".") + "." + &"b".repeat(61);
    for good in ["example.vn", "EXAMPLE.vn.", "a-b.c_d.vn", &longest] {
        assert!(Name::from_text(good).is_some(), "{good}");
    }
    assert_eq!(
        Name::from_text("EXAMPLE.vn."),
        Name::from_text("example.vn")
    );
    for bad in [
        "",
        ".",
        "..",
        "a..b",
        "-a.vn",
        "a-.vn",
        "a b.vn",
        "chào.vn",
        "a\0.vn",
        "10.0.2.2",
        "1",
        &("a".repeat(64) + ".vn"),
        &(longest.clone() + "b"),
    ] {
        assert!(Name::from_text(bad).is_none(), "{bad}");
    }
}
