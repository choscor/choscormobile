use crate::names::{NUMBER, question};
use crate::vectors::{
    ARP_ANSWER, ARP_QUESTION, DATA_V6, DATAGRAM, DATAGRAM_V6, LEASE_AGREED, LEASE_OFFER,
    NAME_ANSWER, NAME_ANSWER_V6, NEIGHBOR_ANSWER, NEIGHBOR_QUESTION, ROUTER, START, START_ANSWER,
};
use crate::{LEASE_NUMBER, PHONE, bytes, packet_in};
use choscormobile_internet::arp;
use choscormobile_internet::dhcp;
use choscormobile_internet::dns::{self, Family};
use choscormobile_internet::ethernet::{Frame, Kind, LONGEST_FRAME};
use choscormobile_internet::ip::{Packet, Protocol};
use choscormobile_internet::neighbors::Message;
use choscormobile_internet::tcp::Segment;
use choscormobile_internet::udp::Datagram;

const ROUNDS: usize = 300_000;
const FEWEST_READ: usize = 10_000;
const WITH_CHECKSUMS: [&str; 7] = [
    DATAGRAM,
    DATAGRAM_V6,
    START_ANSWER,
    DATA_V6,
    ROUTER,
    NEIGHBOR_QUESTION,
    NEIGHBOR_ANSWER,
];
const SHORTEST_TO_REPAIR: usize = 42;
const V4_HEADER: usize = 14;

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

    fn damage(&mut self, octets: &mut Vec<u8>) {
        for _ in 0..=self.below(4) {
            let place = self.below(octets.len());
            octets[place] = self.octet();
        }
        if self.below(4) == 0 {
            octets.truncate(octets.len() / 2 + self.below(octets.len() / 2));
        }
    }
}

fn is_read(frame: &[u8]) -> bool {
    let Some(frame) = Frame::decode(frame) else {
        return false;
    };
    if frame.kind == Kind::Arp {
        return arp::Packet::decode(frame.contents).is_some();
    }
    let Some(packet) = Packet::decode(frame.kind, frame.contents) else {
        return false;
    };
    match packet.route.protocol {
        Protocol::Tcp => Segment::decode(&packet).is_some(),
        Protocol::Udp => Datagram::decode(&packet).is_some(),
        Protocol::IcmpV6 => Message::decode(&packet).is_some(),
    }
}

fn sum_to(start: u32, octets: &[u8]) -> u16 {
    let mut sum = start;
    for pair in octets.chunks(2) {
        sum += u32::from(pair[0]) * 256 + u32::from(*pair.get(1).unwrap_or(&0));
        sum = sum % 65536 + sum / 65536;
    }
    !u16::try_from(sum).unwrap()
}

fn repair_checksums(frame: &mut [u8]) {
    if frame.len() < SHORTEST_TO_REPAIR {
        return;
    }
    let (version, body) = match frame.get(12..14) {
        Some([8, 0]) => (4, frame.len().min(14 + 4 * usize::from(frame[14] & 15))),
        Some([0x86, 0xDD]) if frame.len() >= 54 => (6, 54),
        _ => return,
    };
    if version == 4 && body >= 30 {
        frame[24..26].fill(0);
        let sum = sum_to(0, &frame[V4_HEADER..body]);
        frame[24..26].copy_from_slice(&sum.to_be_bytes());
    }
    let (protocol, addresses) = if version == 4 {
        (frame[23], 26..34)
    } else {
        (frame[20], 22..54)
    };
    let place = body
        + [(6, 16), (17, 6), (58, 2)]
            .iter()
            .find(|(number, _)| *number == protocol)
            .map_or(0, |(_, place)| *place);
    if place == body || frame.len() < place + 2 {
        return;
    }
    let length = if version == 4 {
        usize::from(u16::from_be_bytes([frame[16], frame[17]])).saturating_sub(body - V4_HEADER)
    } else {
        usize::from(u16::from_be_bytes([frame[18], frame[19]]))
    };
    let end = frame.len().min(body + length);
    if end < place + 2 {
        return;
    }
    frame[place..place + 2].fill(0);
    let pseudo = [
        &frame[addresses],
        &u32::try_from(end - body).unwrap().to_be_bytes(),
        &[0, protocol],
        &frame[body..end],
    ]
    .concat();
    let sum = sum_to(0, &pseudo);
    frame[place..place + 2].copy_from_slice(&sum.to_be_bytes());
}

#[test]
fn a_repaired_checksum_is_the_one_of_another_program() {
    for text in WITH_CHECKSUMS {
        let mut frame = bytes(text);
        repair_checksums(&mut frame);
        assert_eq!(frame, bytes(text));
    }
}

#[test]
fn every_frame_cut_short_is_refused() {
    for text in WITH_CHECKSUMS.iter().chain(&[ARP_ANSWER, ARP_QUESTION]) {
        let frame = bytes(text);
        assert!(is_read(&frame));
        for length in 0..frame.len() {
            assert!(!is_read(&frame[..length]), "{length} of {text}");
        }
        let padded = [frame.as_slice(), &[0xAA; 20]].concat();
        assert!(is_read(&padded));
    }
}

#[test]
fn every_single_changed_bit_is_noticed() {
    for text in WITH_CHECKSUMS {
        let whole = bytes(text);
        let is_v4 = packet_in(&whole).unwrap().route.from.is_ipv4();
        for bit in V4_HEADER * 8..whole.len() * 8 {
            let mut frame = whole.clone();
            frame[bit / 8] ^= 1 << (bit % 8);
            let has_no_checksum = !is_v4 && (matches!(bit / 8, 14..18 | 21));
            assert!(has_no_checksum || !is_read(&frame), "bit {bit} of {text}");
        }
    }
}

#[test]
fn random_frames_never_crash_the_phone() {
    let mut random = Random(0x5EED);
    let mut read = 0;
    for round in 0..ROUNDS {
        let whole = bytes(WITH_CHECKSUMS[round % WITH_CHECKSUMS.len()]);
        let kept = random.below(whole.len());
        let mut frame = whole[..kept].to_vec();
        let length = if random.below(50) == 0 {
            LONGEST_FRAME
        } else {
            whole.len() + random.below(20)
        };
        frame.resize_with(length.max(kept), || random.octet());
        repair_checksums(&mut frame);
        read += usize::from(is_read(&frame));
    }
    assert!(read > FEWEST_READ, "only {read} were read");
}

#[test]
fn damaged_frames_with_right_checksums_never_crash_the_phone() {
    let mut random = Random(0x0DA3_A6ED);
    let whole = WITH_CHECKSUMS.map(bytes);
    let mut read = 0;
    for round in 0..ROUNDS {
        let mut frame = whole[round % whole.len()].clone();
        random.damage(&mut frame);
        repair_checksums(&mut frame);
        read += usize::from(is_read(&frame));
    }
    assert!(read > FEWEST_READ, "only {read} were read");
}

#[test]
fn damaged_answers_about_addresses_and_names_never_crash_the_phone() {
    let mut random = Random(0xADD2_E550);
    let leases = [LEASE_OFFER, LEASE_AGREED].map(bytes);
    let names = [NAME_ANSWER, NAME_ANSWER_V6].map(bytes);
    let mut read = [0; 2];
    for round in 0..ROUNDS {
        let mut lease = leases[round % 2].clone();
        let (_, options) = lease.split_at_mut(240);
        let mut options = options.to_vec();
        random.damage(&mut options);
        lease.truncate(240);
        lease.extend(options);
        read[0] += usize::from(dhcp::Answer::decode(PHONE, LEASE_NUMBER, &lease).is_some());

        let mut name = names[round % 2].clone();
        random.damage(&mut name);
        name[..2].copy_from_slice(&NUMBER.to_be_bytes());
        let family = [Family::V4, Family::V6][round % 2];
        let answer = question(family).read_answer(&name);
        read[1] += usize::from(matches!(answer, Some(dns::Answer::Found(_))));
    }
    assert!(read.iter().all(|read| *read > FEWEST_READ), "{read:?}");
}

#[test]
fn a_right_checksum_does_not_excuse_a_wrong_packet() {
    for (reason, text, place, octets) in [
        ("sent by everyone", DATAGRAM, 6, &[0xFF; 6][..]),
        ("sent by nobody", DATAGRAM, 6, &[0; 6]),
        ("of another version", DATAGRAM, 14, &[0x65]),
        ("with a header that is too short", DATAGRAM, 14, &[0x44]),
        ("with more pieces to come", DATAGRAM, 20, &[0x20]),
        ("that is a later piece", DATAGRAM, 21, &[1]),
        ("from nowhere", DATAGRAM, 26, &[0; 4]),
        ("from the phone itself", DATAGRAM, 26, &[127, 0, 0, 1]),
        ("from a group", DATAGRAM, 26, &[224, 0, 0, 1]),
        ("from nowhere in version 6", DATAGRAM_V6, 22, &[0; 16]),
        ("from a group in version 6", DATAGRAM_V6, 22, &[0xFF, 2]),
        ("that says it is shorter", DATAGRAM, 39, &[12]),
        ("that says it is longer", DATAGRAM, 39, &[14]),
        ("that starts and finishes", START, 47, &[3]),
        ("that starts and resets", START, 47, &[6]),
        ("that finishes and resets", START, 47, &[5]),
        ("from no port", START, 34, &[0, 0]),
        ("to no port", START, 36, &[0, 0]),
        ("of a far router", ROUTER, 22, &[0xFD, 0]),
        ("about a group", NEIGHBOR_ANSWER, 62, &[0xFF, 2]),
        (
            "with a station but no address",
            NEIGHBOR_QUESTION,
            22,
            &[0; 16],
        ),
        ("that answers from nowhere", NEIGHBOR_ANSWER, 22, &[0; 16]),
        ("with an unknown code", NEIGHBOR_ANSWER, 55, &[1]),
    ] {
        let mut frame = bytes(text);
        repair_checksums(&mut frame);
        assert!(is_read(&frame));
        frame[place..place + octets.len()].copy_from_slice(octets);
        repair_checksums(&mut frame);
        assert!(!is_read(&frame), "a packet {reason} was read");
    }
}

#[test]
fn a_header_without_room_for_its_addresses_is_refused() {
    let mut frame = bytes(DATAGRAM);
    frame[14] = 0x44;
    repair_checksums(&mut frame);
    assert_eq!(packet_in(&frame), None);
}
