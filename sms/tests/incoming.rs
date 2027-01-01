use choscormobile_sms::address::{Address, Name};
use choscormobile_sms::body::Reference;
use choscormobile_sms::outgoing::Outgoing;
use choscormobile_sms::text::characters;
use choscormobile_sms::time::Moment;
use choscormobile_sms::transfer::{
    Deliver, Delivery, Encoded, Incoming, MOST_OCTETS, Purpose, Report, Submit,
};

const NOW: Moment = Moment {
    unix_seconds: 1_798_813_820,
    quarters_from_utc: 28,
};

fn octets(hexadecimal: &str) -> Vec<u8> {
    let digits: Vec<u8> = hexadecimal
        .chars()
        .filter_map(|digit| digit.to_digit(16))
        .map(|digit| u8::try_from(digit).unwrap())
        .collect();
    digits
        .chunks(2)
        .map(|pair| pair[0] << 4 | pair[1])
        .collect()
}

fn deliver(octets: &[u8]) -> Option<Deliver> {
    match Incoming::decode(octets)? {
        Incoming::Deliver(deliver) => Some(deliver),
        Incoming::Report(_) => None,
    }
}

fn text(deliver: &Deliver) -> String {
    characters([&deliver.body]).collect()
}

fn sender() -> Address {
    Address::parse("0912345678").unwrap()
}

fn texts(text: &str) -> Vec<Encoded> {
    Outgoing::new(text)
        .unwrap()
        .bodies(5)
        .map(|body| Deliver::encode_text(&sender(), NOW, &body))
        .collect()
}

#[test]
fn a_known_message_is_read() {
    let found = deliver(&octets(
        "04 0B 91 4819325476F8 00 00 62 21 13 12 03 02 82 0A E8329BFD4697D9EC37",
    ))
    .unwrap();
    assert_eq!(found.from, sender());
    assert_eq!(found.purpose, Purpose::Person);
    assert_eq!(text(&found), "hellohello");
    let sent_at = found.sent_at.unwrap();
    assert_eq!(sent_at.quarters_from_utc, 28);
    assert_eq!(sent_at.unix_seconds, 1_798_727_420);
}

#[test]
fn a_text_from_a_company_carries_its_name() {
    let found = deliver(&octets(
        "04 0E D0 D637396C7EBBCB 00 08 62211312030282 06 00C2 1EBF 0021",
    ))
    .unwrap();
    assert_eq!(found.from, Address::Name(Name::new("Vodafone").unwrap()));
    assert_eq!(text(&found), "Âế!");
}

#[test]
fn what_the_fake_network_sends_is_read_back() {
    let sent = "Hẹn gặp bạn lúc 7 giờ tối nay nhé. ".repeat(6);
    let found: Vec<Deliver> = texts(&sent)
        .iter()
        .map(|encoded| deliver(encoded.octets()).unwrap())
        .collect();
    assert_eq!(found.len(), 4);
    for (part, number) in found.iter().zip(1..) {
        let place = part.body.place().unwrap();
        assert_eq!(
            (place.reference, place.parts, place.number),
            (Reference::Narrow(5), 4, number)
        );
        assert_eq!((part.from, part.sent_at), (sender(), Some(NOW)));
    }
    let joined: String = characters(found.iter().map(|part| &part.body)).collect();
    assert_eq!(joined, sent);
}

#[test]
fn a_character_cut_by_the_sender_is_put_together() {
    let part = |unit: &str| {
        let message = format!("44 03 81 91F5 00 08 62211312030282 08 05 00 03 01 02 01 {unit}");
        deliver(&octets(&message)).unwrap().body
    };
    let (first, second) = (part("D83D"), part("DC15"));
    assert_eq!(characters([&first, &second]).collect::<String>(), "🐕");
    assert_eq!(
        characters([&second, &first]).collect::<String>(),
        "\u{FFFD}\u{FFFD}"
    );
}

#[test]
fn messages_that_are_not_for_a_person_are_told_apart() {
    let message = |first: &str, protocol: &str, scheme: &str, body: &str| {
        let message = format!("{first} 03 81 91F5 {protocol} {scheme} 62211312030282 {body}");
        deliver(&octets(&message)).unwrap().purpose
    };
    assert_eq!(message("04", "00", "00", "01 61"), Purpose::Person);
    assert_eq!(message("04", "00", "10", "01 61"), Purpose::Person);
    assert_eq!(message("04", "40", "00", "01 61"), Purpose::Silent);
    assert_eq!(message("04", "7F", "F6", "01 61"), Purpose::Chip);
    assert_eq!(message("04", "00", "F6", "01 61"), Purpose::Program);
    assert_eq!(message("04", "00", "24", "01 61"), Purpose::Program);
    assert_eq!(message("04", "00", "C8", "00"), Purpose::Indicator);
    let to_a_port = "09 06 05 04 0B84 23F0 6161";
    assert_eq!(message("44", "00", "04", to_a_port), Purpose::Program);
    assert_eq!(message("44", "00", "08", to_a_port), Purpose::Program);
}

#[test]
fn a_part_with_an_impossible_place_stands_alone() {
    let place = |header: &str| {
        let message = format!("44 03 81 91F5 00 08 62211312030282 {header}");
        deliver(&octets(&message)).unwrap().body.place()
    };
    assert!(place("06 05 00 03 01 02 02").is_some());
    assert!(place("07 06 08 04 0102 02 01").is_some());
    for header in [
        "06 05 00 03 01 00 00",
        "06 05 00 03 01 02 00",
        "06 05 00 03 01 02 03",
        "06 05 00 04 01 02 02",
        "06 05 00 02 01 02 02",
    ] {
        assert_eq!(place(header), None, "{header}");
    }
}

#[test]
fn a_wrong_date_does_not_lose_the_message() {
    for date in [
        "00000000000000",
        "62310013000000",
        "62920213000000",
        "FFFFFFFFFFFFFF",
    ] {
        let found = deliver(&octets(&format!("04 03 81 91F5 00 00 {date} 01 61"))).unwrap();
        assert_eq!(
            (found.sent_at, text(&found).as_str()),
            (None, "a"),
            "{date}"
        );
    }
}

#[test]
fn every_moment_until_2100_is_read_back() {
    let (start, end) = (946_684_800, 4_102_444_800);
    for unix_seconds in (start + 86_400..end - 86_400).step_by(40_009) {
        for quarters_from_utc in [28, 0, -18, 56] {
            let moment = Moment {
                unix_seconds,
                quarters_from_utc,
            };
            let report = Report::encode(1, &sender(), moment, NOW, Delivery::Delivered);
            let Some(Incoming::Report(report)) = Incoming::decode(report.octets()) else {
                panic!("not a report");
            };
            assert_eq!(report.sent_at, Some(moment));
        }
    }
}

#[test]
fn reports_say_what_became_of_a_text() {
    for delivery in [
        Delivery::Delivered,
        Delivery::Unconfirmed,
        Delivery::StillTrying,
        Delivery::Failed,
    ] {
        let encoded = Report::encode(200, &sender(), NOW, NOW, delivery);
        let expected = Report {
            reference: 200,
            to: sender(),
            sent_at: Some(NOW),
            done_at: Some(NOW),
            delivery,
        };
        assert_eq!(
            Incoming::decode(encoded.octets()),
            Some(Incoming::Report(expected))
        );
    }
}

#[test]
fn every_shortened_message_is_refused() {
    let whole = texts(&"Xin chào ".repeat(20));
    for encoded in &whole {
        let octets = encoded.octets();
        assert!(Incoming::decode(octets).is_some());
        for length in 0..octets.len() {
            assert_eq!(Incoming::decode(&octets[..length]), None, "{length}");
        }
    }
}

#[test]
fn impossible_lengths_are_refused() {
    let message = |body: &str| deliver(&octets(&format!("04 03 81 91F5 00 {body}")));
    assert!(message(&format!("00 62211312030282 A0 {}", "00".repeat(140))).is_some());
    assert!(message(&format!("00 62211312030282 A1 {}", "00".repeat(200))).is_none());
    assert!(message(&format!("08 62211312030282 8C {}", "00".repeat(140))).is_some());
    assert!(message(&format!("08 62211312030282 8D {}", "00".repeat(200))).is_none());
    let sender = |length: &str| {
        let message = format!(
            "04 {length} 81 F1 {} 00 00 62211312030282 00",
            "11".repeat(9)
        );
        deliver(&octets(&message))
    };
    assert!(sender("14").is_some());
    assert!(deliver(&octets(&format!("04 15 81 F1 {}", "11".repeat(40)))).is_none());
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 16).unwrap() % limit
    }

    fn octet(&mut self) -> u8 {
        u8::try_from(self.below(256)).unwrap()
    }
}

fn read_everything(octets: &[u8]) -> bool {
    let _ = Submit::decode(octets);
    match Incoming::decode(octets) {
        Some(Incoming::Deliver(deliver)) => {
            let text = text(&deliver);
            assert!(text.chars().count() <= 160);
            assert!(
                text.chars()
                    .all(|found| found == '\n' || !found.is_control())
            );
            assert!(deliver.from.to_string().len() <= 33);
            true
        }
        Some(Incoming::Report(report)) => !report.to.to_string().is_empty(),
        None => false,
    }
}

#[test]
fn random_bytes_never_crash_the_reader() {
    let mut random = Random(0x5EED);
    let mut read = 0;
    for _ in 0..400_000 {
        let mut octets = [0; MOST_OCTETS + 20];
        let length = random.below(octets.len());
        octets[..length].fill_with(|| random.octet());
        octets[1] %= 24;
        read += usize::from(read_everything(&octets[..length]));
    }
    assert!(read > 10_000, "only {read} were read");
}

#[test]
fn damaged_messages_never_crash_the_reader() {
    let mut random = Random(0x0DA3_A6ED);
    let whole = [texts(&"Chào € ".repeat(40)), texts(&"[hello] ".repeat(60))].concat();
    let mut read = 0;
    for round in 0..400_000 {
        let mut octets = whole[round % whole.len()].octets().to_vec();
        for _ in 0..=random.below(4) {
            let place = random.below(octets.len());
            octets[place] = random.octet();
        }
        read += usize::from(read_everything(&octets));
    }
    assert!(read > 10_000, "only {read} were read");
}
