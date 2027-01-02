use crate::arp;
use crate::dhcp::{Options, prefix_bits};
use crate::ethernet::{Frame, Kind};
use crate::ip::{Packet, Protocol, Route};
use crate::name::{LONGEST_NAME, Name, for_each_label};
use crate::neighbors::{Message, Router, for_each_option};
use crate::reader::Reader;
use crate::tcp::most_in_segment;
use core::net::{IpAddr, Ipv6Addr};

const HEADERS: usize = 46;
const OPTIONS: usize = 10;
const NAMES: usize = 6;
const NEIGHBOR: usize = 24;
const NEIGHBOR_OPTIONS: usize = 24;

#[inline(never)]
pub fn is_reached<Value>(value: &Value, case: fn(&Value) -> bool) -> bool {
    case(value)
}

fn up_to<const MOST: usize>(bytes: &[u8; MOST]) -> &[u8] {
    let length: usize = kani::any();
    kani::assume(length <= MOST);
    &bytes[..length]
}

#[kani::proof]
#[kani::unwind(48)]
fn any_frame_is_read_or_refused() {
    let bytes: [u8; HEADERS] = kani::any();
    let bytes = up_to(&bytes);
    let frame = Frame::decode(bytes);
    if let Some(frame) = frame {
        assert!(frame.contents.len() + 14 == bytes.len());
        let answer = arp::Packet::decode(frame.contents);
        kani::cover!(is_reached(&(frame.kind, answer), |(kind, answer)| *kind
            == Kind::Arp
            && answer.is_some()));
        kani::cover!(is_reached(&answer, |answer| answer.is_none()));
    }
    kani::cover!(is_reached(&frame, |frame| frame.is_none()));
}

#[kani::proof]
#[kani::unwind(25)]
fn any_short_packet_of_version_4_is_read_or_refused() {
    let bytes: [u8; 26] = kani::any();
    let bytes = up_to(&bytes);
    let packet = Packet::decode(Kind::V4, bytes);
    if let Some(packet) = packet {
        assert!(packet.contents.len() + 20 <= bytes.len());
        assert!(packet.route.from.is_ipv4() && !packet.route.from.is_multicast());
        assert!(packet.route.protocol != Protocol::IcmpV6);
        kani::cover!(is_reached(&packet, |packet| packet.contents.len() == 6));
        kani::cover!(is_reached(&packet, |packet| packet.contents.is_empty()));
    }
    kani::cover!(is_reached(&packet, |packet| packet.is_none()));
}

#[kani::proof]
#[kani::unwind(48)]
fn any_short_packet_of_version_6_is_read_or_refused() {
    let bytes: [u8; HEADERS] = kani::any();
    let bytes = up_to(&bytes);
    let packet = Packet::decode(Kind::V6, bytes);
    if let Some(packet) = packet {
        assert!(packet.contents.len() + 40 <= bytes.len());
        assert!(packet.route.from.is_ipv6() && !packet.route.from.is_multicast());
        kani::cover!(is_reached(&packet, |packet| packet.contents.len() == 6));
    }
    kani::cover!(is_reached(&packet, |packet| packet.is_none()));
}

#[kani::proof]
#[kani::unwind(12)]
fn any_segment_options_end() {
    let bytes: [u8; OPTIONS] = kani::any();
    let most = most_in_segment(up_to(&bytes));
    kani::cover!(is_reached(&most, |most| most.is_some()));
    kani::cover!(is_reached(&most, |most| most.is_none()));
}

#[kani::proof]
#[kani::unwind(12)]
fn any_lease_options_end() {
    let bytes: [u8; OPTIONS] = kani::any();
    let options = Options::decode(up_to(&bytes));
    kani::cover!(is_reached(&options, |options| options.is_some()));
    kani::cover!(is_reached(&options, |options| options.is_none()));
}

#[kani::proof]
fn a_mask_gives_its_number_of_bits() {
    let mask: u32 = kani::any();
    let bits = prefix_bits(mask);
    if let Some(bits) = bits {
        assert!(u64::from(mask) == (1 << 32) - (1 << (32 - u32::from(bits))));
    }
    kani::cover!(is_reached(&bits, |bits| *bits == Some(0)));
    kani::cover!(is_reached(&bits, |bits| *bits == Some(32)));
    kani::cover!(is_reached(&bits, |bits| bits.is_none()));
}

#[kani::proof]
#[kani::unwind(18)]
fn any_name_ends() {
    let bytes: [u8; NAMES] = kani::any();
    let start: usize = kani::any();
    let message = up_to(&bytes);
    let end = for_each_label(message, start, |label| {
        assert!(!label.is_empty() && label.len() < 192);
        Some(())
    });
    if let Some(end) = end {
        assert!(start < end && end <= message.len());
    }
    kani::cover!(is_reached(&end, |end| end.is_some()));
    kani::cover!(is_reached(&end, |end| end.is_none()));
}

#[kani::proof]
#[kani::unwind(6)]
fn a_label_never_leaves_its_name() {
    let mut name = Name::EMPTY;
    name.used = kani::any();
    let before = name.octets().len();
    let label = [b'A'; 2];
    let label = up_to(&label);
    let pushed = name.push_label(label);
    if pushed.is_some() {
        assert!(name.octets().len() == before + 1 + label.len());
    }
    assert!(name.octets().len() <= LONGEST_NAME);
    kani::cover!(is_reached(&pushed, |pushed| pushed.is_some()));
    kani::cover!(is_reached(&pushed, |pushed| pushed.is_none()));
}

#[kani::proof]
#[kani::unwind(5)]
fn any_options_of_neighbors_end() {
    let bytes: [u8; NEIGHBOR_OPTIONS] = kani::any();
    let mut count = 0_usize;
    let read = for_each_option(Reader(up_to(&bytes)), |_, value| {
        assert!(value.len() % 8 == 6);
        count += 1;
    });
    assert!(count <= NEIGHBOR_OPTIONS / 8);
    kani::cover!(is_reached(&(read, count), |(read, count)| read.is_some()
        && *count == NEIGHBOR_OPTIONS / 8));
    kani::cover!(is_reached(&read, |read| read.is_none()));
}

#[kani::proof]
#[kani::unwind(18)]
fn any_option_of_a_router_is_learned_or_ignored() {
    let value: [u8; 38] = kani::any();
    let mut router = Router::default();
    router.learn(kani::any(), up_to(&value));
    kani::cover!(is_reached(&router, |router| router.prefix.is_some()));
    kani::cover!(is_reached(&router, |router| router.station.is_some()));
    kani::cover!(is_reached(&router, |router| router.name_servers[1].is_some()));
    kani::cover!(is_reached(&router, |router| *router == Router::default()));
}

#[kani::proof]
#[kani::unwind(4)]
fn any_neighbor_message_without_options_is_read_or_refused() {
    let bytes: [u8; NEIGHBOR] = kani::any();
    let from = Ipv6Addr::from_bits(kani::any());
    let message = Message::decode_contents(from, &bytes);
    let kind = kind_of(message.as_ref());
    kani::cover!(is_reached(&kind, |kind| *kind == 0));
    kani::cover!(is_reached(&kind, |kind| *kind == 1));
    kani::cover!(is_reached(&kind, |kind| *kind == 2));
}

#[inline(never)]
const fn kind_of(message: Option<&Message>) -> u8 {
    match message {
        Some(Message::Ask { .. }) => 0,
        Some(Message::Answer { .. }) => 1,
        None => 2,
        Some(_) => 3,
    }
}

#[kani::proof]
#[kani::unwind(2)]
fn neighbor_messages_from_beyond_a_router_never_count() {
    let contents: [u8; 24] = kani::any();
    let hops: u8 = kani::any();
    kani::assume(hops != 255);
    let packet = Packet {
        route: Route {
            from: IpAddr::V6(Ipv6Addr::from_bits(kani::any())),
            to: IpAddr::V6(Ipv6Addr::from_bits(kani::any())),
            protocol: Protocol::IcmpV6,
            hops,
        },
        contents: &contents,
    };
    assert!(Message::decode(&packet).is_none());
}
