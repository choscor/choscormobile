mod home;
mod lines;
mod strangers;
#[path = "../packets/answers.rs"]
mod vectors;

use choscormobile_internet::connection::{End, Phase, Read};
use choscormobile_internet::dns::{Answer, Family};
use choscormobile_internet::internet::{
    Addresses, MOST_CONNECTIONS_OF_ONE, MOST_LOOKUPS_OF_ONE, Reach, Refused, Target,
};
use choscormobile_internet::name::Name;
use choscormobile_internet::places::Ticket;
use choscormobile_internet::tcp::Mark;
use choscormobile_internet::time::Moment;
use core::net::IpAddr;
use home::{
    Habits, Home, LEASE_SECONDS, PHONE_V4, ROUTER_V4, SERVER_V4, Seen, router_message, server_v6,
};

pub const APP: u64 = 7;
const OTHER_APP: u64 = 8;
const SECOND: u64 = 1_000;
const HOUR: u64 = 3_600 * SECOND;

pub const fn server(address: IpAddr) -> Target {
    Target {
        address,
        port: 443,
        reach: Reach::Internet,
    }
}

pub fn host() -> Name {
    Name::from_text("www.example.vn").unwrap()
}

impl Home {
    pub fn look_up(&mut self, family: Family) -> Ticket {
        let now = Moment(self.now);
        self.phone.look_up(APP, host(), family, now).unwrap()
    }

    pub fn connect(&mut self, address: IpAddr) -> Ticket {
        let now = Moment(self.now);
        self.phone.connect(APP, server(address), now).unwrap()
    }

    pub fn phase(&mut self, ticket: Ticket) -> Phase {
        self.phone.connection(APP, ticket).unwrap().phase()
    }

    pub fn echoes(&mut self, ticket: Ticket, words: &[u8]) -> bool {
        let now = Moment(self.now);
        let connection = self.phone.connection(APP, ticket).unwrap();
        assert_eq!(connection.write(words), words.len());
        self.exchange();
        let mut room = [0; 64];
        let connection = self.phone.connection(APP, ticket).unwrap();
        connection.read(&mut room, now) == Read::Bytes(words.len()) && room.starts_with(words)
    }

    fn addresses(&self) -> Addresses {
        self.phone.addresses(Moment(self.now))
    }
}

#[test]
fn the_phone_gets_its_addresses_and_then_sleeps() {
    let mut home = Home::new(Habits::GOOD);
    home.run_until(20 * SECOND);
    let Addresses { v4, v6 } = home.addresses();
    assert_eq!(v4, Some(PHONE_V4));
    assert!(
        v6.unwrap()
            .octets()
            .starts_with(&[0xFD, 0, 0, 1, 0, 2, 0, 3])
    );
    let is_lease = |seen: &Seen| matches!(seen, Seen::LeaseAsked { .. });
    assert_eq!(home.count(is_lease), 2);
    assert_eq!(home.count(|seen| *seen == Seen::RouterAsked), 1);
    assert_eq!(
        home.count(|seen| matches!(seen, Seen::AddressChecked(_))),
        2
    );
    let wakes_at = home.phone.wakes_at(Moment(home.now)).unwrap().0;
    assert_eq!(wakes_at, LEASE_SECONDS / 2 * SECOND);
}

#[test]
fn a_lease_is_renewed_from_its_server_and_kept() {
    let mut home = Home::after_start(Habits::GOOD);
    home.run_until(LEASE_SECONDS * SECOND * 3);
    assert_eq!(home.addresses().v4, Some(PHONE_V4));
    let renewals = home.count(|seen| matches!(seen, Seen::LeaseAsked { kind: 3, .. }));
    assert!((5..=6).contains(&renewals), "{renewals} renewals");
    let to = ROUTER_V4.into();
    let first = home.seen.iter().find_map(|(_, seen)| match seen {
        Seen::LeaseAsked { to, .. } => Some(*to),
        _ => None,
    });
    assert!(first == Some(to) || first == Some([255; 4].into()));
}

#[test]
fn an_address_is_given_back_when_its_lease_ends() {
    let mut home = Home::after_start(Habits::GOOD);
    let connection = home.connect(SERVER_V4);
    home.exchange();
    assert_eq!(home.phase(connection), Phase::Open);
    home.habits = Habits::SILENT;
    home.run_until((LEASE_SECONDS - 1) * SECOND);
    assert_eq!(home.addresses().v4, Some(PHONE_V4));
    home.run_until((LEASE_SECONDS + 1) * SECOND);
    assert_eq!(home.addresses().v4, None);
    assert_eq!(home.phase(connection), Phase::Ended(End::Abandoned));
    let now = Moment(home.now);
    let refused = home.phone.connect(APP, server(SERVER_V4), now);
    assert_eq!(refused, Err(Refused::NoNetwork));
    home.habits = Habits::GOOD;
    home.run_until((LEASE_SECONDS + 400) * SECOND);
    assert_eq!(home.addresses().v4, Some(PHONE_V4));
}

#[test]
fn a_network_without_a_router_hardly_wakes_the_phone() {
    let mut home = Home::new(Habits::SILENT);
    home.run_until(HOUR);
    let sent_in_first_hour = home.seen.len();
    assert!(sent_in_first_hour < 30, "{sent_in_first_hour} packets");
    home.run_until(2 * HOUR);
    let sent = home.seen.len() - sent_in_first_hour;
    assert!(sent <= 12, "{sent} packets");
    let now = Moment(home.now);
    let refused = home.phone.look_up(APP, host(), Family::V4, now);
    assert_eq!(refused, Err(Refused::NoNetwork));
}

#[test]
fn a_name_is_found_and_its_server_answers() {
    for family in [Family::V4, Family::V6] {
        let mut home = Home::after_start(Habits::GOOD);
        let lookup = home.look_up(family);
        home.exchange();
        let Some(Answer::Found(found)) = home.phone.take_answer(APP, lookup) else {
            panic!("no answer");
        };
        assert_eq!(home.phone.take_answer(APP, lookup), None);
        let address = found.addresses[0].unwrap();
        let expected = if family == Family::V4 {
            SERVER_V4
        } else {
            server_v6().into()
        };
        assert_eq!(address, expected);
        let connection = home.connect(address);
        home.exchange();
        assert_eq!(home.phase(connection), Phase::Open);
        for _ in 0..50 {
            assert!(home.echoes(connection, b"xin chao"));
            home.now += SECOND;
        }
        let asked = home.count(|seen| matches!(seen, Seen::StationAsked(_)));
        assert!((1..=3).contains(&asked), "asked {asked} times");
        home.phone.connection(APP, connection).unwrap().finish();
        home.run_until(home.now + 20 * SECOND);
        assert_eq!(home.phase(connection), Phase::Ended(End::Finished));
    }
}

#[test]
fn a_silent_network_ends_every_question() {
    let mut home = Home::after_start(Habits::GOOD);
    home.habits = Habits::SILENT;
    let lookup = home.look_up(Family::V4);
    let connection = home.connect(SERVER_V4);
    home.run_until(home.now + 200 * SECOND);
    assert_eq!(
        home.phone.take_answer(APP, lookup),
        Some(Answer::ServerFailed)
    );
    assert_eq!(home.phase(connection), Phase::Ended(End::NoAnswer));
    assert!(home.seen.len() < 40, "{} packets", home.seen.len());
}

#[test]
fn a_silent_name_server_is_replaced_by_the_next() {
    let mut home = Home::after_start(Habits::GOOD);
    home.habits.answers_names = false;
    let lookup = home.look_up(Family::V4);
    home.run_until(home.now + 60 * SECOND);
    assert_eq!(
        home.phone.take_answer(APP, lookup),
        Some(Answer::ServerFailed)
    );
    let mut servers: Vec<_> = home.names.iter().map(|(_, server, _)| *server).collect();
    assert_eq!(servers.len(), 6);
    servers.sort_unstable();
    servers.dedup();
    assert_eq!(servers.len(), 4);
    let mut ports: Vec<_> = home.names.iter().map(|(ports, ..)| ports.from).collect();
    ports.sort_unstable();
    ports.dedup();
    assert_eq!(ports.len(), 6, "a port was used twice");
}

#[test]
fn a_taken_address_is_not_used() {
    for (objects, gets_address) in [(1, true), (2, true), (3, false)] {
        let mut home = Home::new(Habits {
            objects,
            ..Habits::GOOD
        });
        home.run_until(30 * SECOND);
        assert_eq!(home.addresses().v6.is_some(), gets_address);
        assert_eq!(home.addresses().v4, Some(PHONE_V4));
        let checked: Vec<_> = home
            .seen
            .iter()
            .filter_map(|(_, seen)| match seen {
                Seen::AddressChecked(address) => Some(*address),
                _ => None,
            })
            .collect();
        if let Some(own) = home.addresses().v6 {
            assert!(!checked[..objects].contains(&own));
        }
    }
}

#[test]
fn a_router_that_leaves_is_no_longer_used() {
    let mut home = Home::after_start(Habits::GOOD);
    home.give(&router_message(0));
    let now = Moment(home.now);
    let target = server(server_v6().into());
    assert_eq!(
        home.phone.connect(APP, target, now),
        Err(Refused::NoNetwork)
    );
    home.give(&router_message(1800));
    assert!(home.phone.connect(APP, target, now).is_ok());
    home.run_until(home.now + 1_801 * SECOND);
    let now = Moment(home.now);
    assert_eq!(
        home.phone.connect(APP, target, now),
        Err(Refused::NoNetwork)
    );
}

#[test]
fn an_app_cannot_touch_what_belongs_to_another() {
    let mut home = Home::after_start(Habits::GOOD);
    let connection = home.connect(SERVER_V4);
    let lookup = home.look_up(Family::V4);
    home.exchange();
    assert!(home.phone.connection(OTHER_APP, connection).is_none());
    assert_eq!(home.phone.take_answer(OTHER_APP, lookup), None);
    home.phone.leave(OTHER_APP, connection);
    home.phone.leave_all(OTHER_APP);
    assert!(home.echoes(connection, b"mine"));
    assert!(home.phone.take_answer(APP, lookup).is_some());
    for guess in 0..1 << 12 {
        assert!(home.phone.connection(OTHER_APP, Ticket(guess)).is_none());
    }
}

#[test]
fn a_ticket_is_worth_nothing_after_leaving() {
    let mut home = Home::after_start(Habits::GOOD);
    let old = home.connect(SERVER_V4);
    home.exchange();
    home.phone.leave(APP, old);
    home.exchange();
    assert_eq!(home.count(|seen| *seen == Seen::Segment(Mark::Reset, 0)), 1);
    let new = home.connect(SERVER_V4);
    assert_ne!(old, new);
    assert!(home.phone.connection(APP, old).is_none());
    assert!(home.phone.connection(APP, new).is_some());
}

#[test]
fn one_app_cannot_take_all_connections() {
    let mut home = Home::after_start(Habits::GOOD);
    for _ in 0..MOST_CONNECTIONS_OF_ONE {
        home.connect(SERVER_V4);
    }
    for _ in 0..MOST_LOOKUPS_OF_ONE {
        home.look_up(Family::V4);
    }
    home.exchange();
    let now = Moment(home.now);
    let connect = home.phone.connect(APP, server(SERVER_V4), now);
    assert_eq!(connect, Err(Refused::TooMany));
    let look_up = home.phone.look_up(APP, host(), Family::V4, now);
    assert_eq!(look_up, Err(Refused::TooMany));
    for other in 100..103 {
        for _ in 0..MOST_CONNECTIONS_OF_ONE {
            assert!(home.phone.connect(other, server(SERVER_V4), now).is_ok());
        }
    }
    let connect = home.phone.connect(OTHER_APP, server(SERVER_V4), now);
    assert_eq!(connect, Err(Refused::TooMany));
    home.phone.leave_all(APP);
    home.exchange();
    let connect = home.phone.connect(OTHER_APP, server(SERVER_V4), now);
    assert!(connect.is_ok());
}

#[test]
fn nearby_devices_and_the_phone_itself_are_out_of_reach() {
    let mut home = Home::after_start(Habits::GOOD);
    let now = Moment(home.now);
    let own = home.addresses().v6.unwrap();
    for (address, reach) in [
        ("10.0.2.2", Reach::Internet),
        ("192.168.1.1", Reach::Internet),
        ("169.254.1.1", Reach::Internet),
        ("fe80::2", Reach::Internet),
        ("fd00::3", Reach::Internet),
        ("fd00:1:2:3::9", Reach::Internet),
        ("127.0.0.1", Reach::NearbyToo),
        ("0.0.0.0", Reach::NearbyToo),
        ("255.255.255.255", Reach::NearbyToo),
        ("224.0.0.1", Reach::NearbyToo),
        ("::1", Reach::NearbyToo),
        ("::", Reach::NearbyToo),
        ("ff02::1", Reach::NearbyToo),
        ("::ffff:203.0.113.7", Reach::NearbyToo),
        (&PHONE_V4.to_string(), Reach::NearbyToo),
        (&own.to_string(), Reach::NearbyToo),
    ] {
        let target = Target {
            address: address.parse().unwrap(),
            port: 443,
            reach,
        };
        assert_eq!(
            home.phone.connect(APP, target, now),
            Err(Refused::NotAllowed),
            "{address}"
        );
    }
    let nearby = Target {
        reach: Reach::NearbyToo,
        ..server(ROUTER_V4.into())
    };
    assert!(home.phone.connect(APP, nearby, now).is_ok());
}
