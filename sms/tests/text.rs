use choscormobile_sms::alphabet::{ESCAPE, Septets, basic, escaped};
use choscormobile_sms::body::Body;
use choscormobile_sms::coding::Coding;
use choscormobile_sms::outgoing::{MOST_PARTS, Outgoing, Refused};
use choscormobile_sms::text::characters;

fn bodies(text: &str) -> Vec<Body> {
    Outgoing::new(text).unwrap().bodies(9).collect()
}

fn joined(bodies: &[Body]) -> String {
    characters(bodies).collect()
}

fn sizes(text: &str) -> (Coding, u8) {
    let outgoing = Outgoing::new(text).unwrap();
    (outgoing.coding(), outgoing.parts())
}

#[test]
fn every_character_of_the_alphabet_has_one_septet() {
    let mut known = 0;
    for character in '\0'..=char::MAX {
        known += match Septets::of(character) {
            Some(Septets::One(septet)) => {
                assert_eq!(basic(septet), character);
                1
            }
            Some(Septets::Escaped(septet)) => {
                assert_eq!(escaped(septet), character);
                1
            }
            None => 0,
        };
    }
    assert_eq!(known, 127 + 10);
    assert_eq!(Septets::of(' '), Some(Septets::One(0x20)));
}

#[test]
fn a_text_has_as_many_parts_as_the_standard_allows() {
    let vietnamese = "ế";
    for (text, expected) in [
        ("a".repeat(160), (Coding::Septets, 1)),
        ("a".repeat(161), (Coding::Septets, 2)),
        ("a".repeat(306), (Coding::Septets, 2)),
        ("a".repeat(307), (Coding::Septets, 3)),
        ("€".repeat(80), (Coding::Septets, 1)),
        ("€".repeat(81), (Coding::Septets, 2)),
        ("€".repeat(152), (Coding::Septets, 2)),
        ("€".repeat(153), (Coding::Septets, 3)),
        (vietnamese.repeat(70), (Coding::Wide, 1)),
        (vietnamese.repeat(71), (Coding::Wide, 2)),
        (vietnamese.repeat(134), (Coding::Wide, 2)),
        (vietnamese.repeat(135), (Coding::Wide, 3)),
        ("🐕".repeat(35), (Coding::Wide, 1)),
        ("🐕".repeat(66), (Coding::Wide, 2)),
        ("🐕".repeat(67), (Coding::Wide, 3)),
    ] {
        assert_eq!(
            sizes(&text),
            expected,
            "{} characters",
            text.chars().count()
        );
        assert_eq!(joined(&bodies(&text)), text);
    }
    let most = 153 * usize::from(MOST_PARTS);
    assert_eq!(sizes(&"a".repeat(most)).1, MOST_PARTS);
    assert_eq!(Outgoing::new(&"a".repeat(most + 1)), Err(Refused::TooLong));
    assert_eq!(Outgoing::new(&"ế".repeat(1_000_000)), Err(Refused::TooLong));
    assert_eq!(Outgoing::new(""), Err(Refused::Empty));
}

#[test]
fn vietnamese_survives_with_every_mark() {
    let marked = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ";
    let text = format!("{marked}{} Chúc mừng năm mới 🎉", marked.to_uppercase());
    let bodies = bodies(&text);
    assert_eq!(bodies.len(), 3);
    assert_eq!(joined(&bodies), text);
}

#[test]
fn no_character_is_cut_between_two_parts() {
    for before in 0..140 {
        for character in ["€", "🐕"] {
            let text = format!("{}{}", "a".repeat(before), character.repeat(150));
            for body in bodies(&text) {
                let alone = joined(&[body]);
                assert!(
                    alone
                        .chars()
                        .all(|found| found == 'a' || character.contains(found))
                );
            }
        }
    }
}

#[test]
fn the_parts_of_a_text_say_where_they_belong() {
    let bodies = bodies(&"a".repeat(400));
    let places: Vec<_> = bodies
        .iter()
        .map(|body| body.place().unwrap())
        .map(|place| (place.number, place.parts))
        .collect();
    assert_eq!(places, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(self::bodies("a")[0].place(), None);
}

#[test]
fn control_characters_from_strangers_do_not_reach_the_screen() {
    let text = "a\u{0}b\u{1B}c\u{7F}d\u{9B}e\r\nf\rg\r\r\nhế";
    assert_eq!(joined(&bodies(text)), "a b c d e\nf\ng\n\nhế");
    assert_eq!(joined(&bodies("a\u{C}b")), "a b");
    assert_eq!(ESCAPE, 0x1B);
}
