mod answers;
mod damage;
mod names;
mod vectors;

use choscormobile_internet::arp;
use choscormobile_internet::dhcp::{Answer, Lease, Request};
use choscormobile_internet::ethernet::{Frame, HEADER_BYTES, Kind, LONGEST_FRAME, Station, header};
use choscormobile_internet::ip::{Packet, Protocol, Route};
use choscormobile_internet::neighbors::{
    EVERY_ROUTER, Message, Prefix, Router, group_of, station_of_group,
};
use choscormobile_internet::tcp::{Mark, Segment};
use choscormobile_internet::udp::{Datagram, Ports};
use core::net::{IpAddr, Ipv4Addr};

pub const PHONE: Station = Station([0x52, 0x54, 0, 0x12, 0x34, 0x56]);
pub const ROUTER: Station = Station([0x52, 0x55, 0x0A, 0, 2, 2]);
pub const LEASE_NUMBER: u32 = 0x1122_3344;
const PHONE_V4: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 15);
const ROUTER_V4: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 2);

pub fn bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

pub fn packet_in(frame: &[u8]) -> Option<Packet<'_>> {
    let frame = Frame::decode(frame)?;
    Packet::decode(frame.kind, frame.contents)
}

fn address(text: &str) -> IpAddr {
    text.parse().unwrap()
}

fn route(from: &str, to: &str, protocol: Protocol, hops: u8) -> Route {
    Route {
        from: address(from),
        to: address(to),
        protocol,
        hops,
    }
}

fn sent_by_phone(
    to: Station,
    kind: Kind,
    write: impl FnOnce(&mut [u8]) -> Option<usize>,
) -> Vec<u8> {
    let mut frame = [0xEE; LONGEST_FRAME];
    frame[..HEADER_BYTES].copy_from_slice(&header(to, PHONE, kind));
    let used = write(&mut frame[HEADER_BYTES..]).unwrap();
    frame[..HEADER_BYTES + used].to_vec()
}

#[test]
fn the_phone_finds_and_answers_a_station() {
    let question = arp::Packet {
        purpose: arp::Purpose::Ask,
        station: PHONE,
        address: PHONE_V4,
        about: ROUTER_V4,
    };
    let sent = sent_by_phone(Station::EVERYONE, Kind::Arp, |room| question.encode(room));
    assert_eq!(sent, bytes(vectors::ARP_QUESTION));
    let received = bytes(vectors::ARP_ANSWER);
    let frame = Frame::decode(&received).unwrap();
    assert_eq!(
        (frame.to, frame.from, frame.kind),
        (PHONE, ROUTER, Kind::Arp)
    );
    let answer = arp::Packet {
        purpose: arp::Purpose::Answer { to: PHONE },
        station: ROUTER,
        address: ROUTER_V4,
        about: PHONE_V4,
    };
    assert_eq!(arp::Packet::decode(frame.contents), Some(answer));
    let mut room = [0; arp::PACKET_BYTES];
    assert_eq!(answer.encode(&mut room), Some(arp::PACKET_BYTES));
    assert_eq!(room, frame.contents);
}

#[test]
fn datagrams_agree_with_another_program() {
    let datagram = Datagram {
        ports: Ports {
            from: 50000,
            to: 53,
        },
        contents: b"hello",
    };
    for (expected, kind, from, to) in [
        (vectors::DATAGRAM, Kind::V4, "10.0.2.15", "10.0.2.3"),
        (vectors::DATAGRAM_V6, Kind::V6, "fd00::15", "fd00::3"),
    ] {
        let route = route(from, to, Protocol::Udp, 64);
        let sent = sent_by_phone(ROUTER, kind, |room| datagram.encode(route, room));
        assert_eq!(sent, bytes(expected));
        let packet = packet_in(&sent).unwrap();
        assert_eq!(packet.route, route);
        assert_eq!(Datagram::decode(&packet), Some(datagram));
    }
}

#[test]
fn a_datagram_may_leave_out_its_checksum_only_on_version_4() {
    for (text, header, is_read) in [
        (vectors::DATAGRAM, 34, true),
        (vectors::DATAGRAM_V6, 54, false),
    ] {
        let mut frame = bytes(text);
        frame[header + 6..header + 8].fill(0);
        let packet = packet_in(&frame).unwrap();
        assert_eq!(Datagram::decode(&packet).is_some(), is_read);
    }
}

#[test]
fn segments_agree_with_another_program() {
    let start = Segment {
        ports: Ports {
            from: 50000,
            to: 443,
        },
        sequence: 0x0102_0304,
        acknowledges: None,
        mark: Mark::Start,
        window: u16::MAX,
        most_in_segment: Some(1460),
        contents: &[],
    };
    let to_router = route("10.0.2.15", "10.0.2.2", Protocol::Tcp, 64);
    let sent = sent_by_phone(ROUTER, Kind::V4, |room| start.encode(to_router, room));
    assert_eq!(sent, bytes(vectors::START));
    assert_eq!(Segment::decode(&packet_in(&sent).unwrap()), Some(start));

    let data = Segment {
        sequence: 7,
        acknowledges: Some(8),
        mark: Mark::Nothing,
        window: 1000,
        most_in_segment: None,
        contents: b"odd",
        ..start
    };
    let to_router = route("fd00::15", "fd00::2", Protocol::Tcp, 64);
    let sent = sent_by_phone(ROUTER, Kind::V6, |room| data.encode(to_router, room));
    assert_eq!(sent, bytes(vectors::DATA_V6));
    assert_eq!(Segment::decode(&packet_in(&sent).unwrap()), Some(data));
}

#[test]
fn a_server_may_use_options_the_phone_does_not_know() {
    let frame = bytes(vectors::START_ANSWER);
    let answer = Segment::decode(&packet_in(&frame).unwrap()).unwrap();
    assert_eq!(answer.acknowledges, Some(0x0102_0305));
    assert_eq!(answer.mark, Mark::Start);
    assert_eq!(answer.most_in_segment, Some(1400));
    assert_eq!(answer.contents, []);
}

#[test]
fn a_router_describes_its_network() {
    let frame = bytes(vectors::ROUTER);
    let expected = Router {
        seconds: 1800,
        station: Some(ROUTER),
        prefix: Some(Prefix {
            first_half: [0xFD, 0, 0, 1, 0, 2, 0, 3],
            is_on_this_network: true,
            gives_addresses: true,
            seconds: 86400,
        }),
        name_servers: ["fd00::3".parse().ok(), "fd00::4".parse().ok(), None],
        name_server_seconds: 600,
    };
    assert_eq!(
        Message::decode(&packet_in(&frame).unwrap()),
        Some(Message::Router(expected))
    );
}

#[test]
fn neighbor_messages_agree_with_another_program() {
    let phone = "fe80::15".parse().unwrap();
    let router = "fe80::2".parse().unwrap();
    let group = group_of(router);
    for (message, to, station, expected) in [
        (
            Message::AskRouters {
                station: Some(PHONE),
            },
            EVERY_ROUTER,
            ROUTER,
            vectors::ROUTER_QUESTION,
        ),
        (
            Message::Ask {
                about: router,
                station: Some(PHONE),
            },
            group,
            ROUTER,
            vectors::NEIGHBOR_QUESTION,
        ),
        (
            Message::Answer {
                about: phone,
                station: Some(PHONE),
                was_asked: true,
            },
            router,
            ROUTER,
            vectors::NEIGHBOR_ANSWER,
        ),
    ] {
        let sent = sent_by_phone(station, Kind::V6, |room| message.encode(phone, to, room));
        assert_eq!(sent, bytes(expected));
        let is_read = !matches!(message, Message::AskRouters { .. });
        let read = Message::decode(&packet_in(&sent).unwrap());
        assert_eq!(read, is_read.then_some(message));
    }
    assert_eq!(
        station_of_group(group),
        Station([0x33, 0x33, 0xFF, 0, 0, 2])
    );
}

#[test]
fn neighbor_messages_from_beyond_a_router_are_refused() {
    for text in [
        vectors::ROUTER,
        vectors::NEIGHBOR_QUESTION,
        vectors::NEIGHBOR_ANSWER,
    ] {
        let mut frame = bytes(text);
        assert!(Message::decode(&packet_in(&frame).unwrap()).is_some());
        frame[21] = 254;
        assert_eq!(Message::decode(&packet_in(&frame).unwrap()), None);
    }
}

#[test]
fn asking_for_an_address_agrees_with_another_program() {
    let server = ROUTER_V4;
    let address = PHONE_V4;
    for (request, expected) in [
        (Request::Discover, vectors::LEASE_DISCOVER),
        (Request::Accept { address, server }, vectors::LEASE_ACCEPT),
        (Request::Renew { address }, vectors::LEASE_RENEW),
    ] {
        let mut room = [0xEE; 400];
        let used = request.encode(PHONE, LEASE_NUMBER, &mut room).unwrap();
        assert_eq!(room[..used], bytes(expected));
    }
}

#[test]
fn an_address_is_offered_agreed_and_refused() {
    let lease = Lease {
        address: PHONE_V4,
        prefix_bits: 24,
        router: Some(ROUTER_V4),
        name_servers: [
            Some(Ipv4Addr::new(10, 0, 2, 3)),
            Some(Ipv4Addr::new(10, 0, 2, 4)),
            None,
        ],
        seconds: 86400,
        server: ROUTER_V4,
    };
    for (text, expected) in [
        (vectors::LEASE_OFFER, Answer::Offer(lease)),
        (vectors::LEASE_AGREED, Answer::Agree(lease)),
        (vectors::LEASE_REFUSED, Answer::Refuse),
    ] {
        let message = bytes(text);
        assert_eq!(
            Answer::decode(PHONE, LEASE_NUMBER, &message),
            Some(expected)
        );
        assert_eq!(Answer::decode(ROUTER, LEASE_NUMBER, &message), None);
        assert_eq!(Answer::decode(PHONE, LEASE_NUMBER + 1, &message), None);
    }
    assert!(lease.is_on_this_network(ROUTER_V4));
    assert!(!lease.is_on_this_network(Ipv4Addr::new(10, 0, 3, 2)));
}

#[test]
fn impossible_addresses_and_masks_are_refused() {
    let offer = bytes(vectors::LEASE_OFFER);
    let mask = offer
        .windows(4)
        .position(|window| window == [255, 255, 255, 0])
        .unwrap();
    for (place, value) in [
        (16, [0, 0, 0, 0]),
        (16, [127, 0, 0, 1]),
        (16, [224, 0, 0, 1]),
        (16, [10, 0, 2, 0]),
        (16, [10, 0, 2, 255]),
        (mask, [255, 0, 255, 0]),
        (mask, [0, 0, 0, 0]),
    ] {
        let mut wrong = offer.clone();
        wrong[place..place + 4].copy_from_slice(&value);
        assert_eq!(
            Answer::decode(PHONE, LEASE_NUMBER, &wrong),
            None,
            "{value:?}"
        );
    }
}
