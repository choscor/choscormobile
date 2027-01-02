use crate::arp;
use crate::connection::{Connection, LARGEST_SEGMENT_V4, LARGEST_SEGMENT_V6, Phase};
use crate::dhcp::{self, CLIENT_PORT, Lease, SERVER_PORT};
use crate::dns::{self, Family, LONGEST_QUESTION};
use crate::ethernet::{Frame, HEADER_BYTES, Kind, Station, header};
use crate::ip::{Packet, Protocol, Route, USUAL_HOPS};
use crate::leasing::Leasing;
use crate::name::Name;
use crate::neighbors::{EVERY_ROUTER, EVERYONE, Message, group_of, station_of_group};
use crate::random::Random;
use crate::resolver::Lookup;
use crate::site::{Question, Site};
use crate::table::{Neighbors, Way};
use crate::tcp::Segment;
use crate::time::{Moment, earliest};
use crate::udp::{Datagram, Ports};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const MOST_CONNECTIONS: usize = 32;
pub const MOST_CONNECTIONS_OF_ONE: usize = 8;
pub const MOST_LOOKUPS: usize = 16;
pub const MOST_LOOKUPS_OF_ONE: usize = 4;

const MOST_ANSWERS_WAITING: usize = 4;
const INDEX_BITS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NoNetwork,
    TooMany,
    NotAllowed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Internet,
    NearbyToo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub address: IpAddr,
    pub port: u16,
    pub reach: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Addresses {
    pub v4: Option<Ipv4Addr>,
    pub v6: Option<Ipv6Addr>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply {
    Arp {
        to: Station,
        address: Ipv4Addr,
    },
    Neighbor {
        to: Ipv6Addr,
        station: Station,
        about: Ipv6Addr,
        was_asked: bool,
    },
}

struct Owned<Value> {
    owner: Option<u64>,
    generation: u32,
    value: Value,
}

struct Places<Value> {
    all: Vec<Option<Owned<Value>>>,
    most: usize,
    generation: u32,
}

struct Open {
    route: Route,
    connection: Box<Connection>,
}

pub struct Internet<Chance> {
    station: Station,
    random: Chance,
    leasing: Leasing,
    site: Site,
    neighbors: Neighbors,
    lookups: Places<Lookup>,
    connections: Places<Open>,
    replies: [Option<Reply>; MOST_ANSWERS_WAITING],
    turn: usize,
}

impl<Value> Places<Value> {
    const fn new(most: usize) -> Self {
        Self {
            all: Vec::new(),
            most,
            generation: 0,
        }
    }

    fn count(&self, owner: u64) -> usize {
        let is_its = |place: &&Owned<Value>| place.owner == Some(owner);
        self.all.iter().flatten().filter(is_its).count()
    }

    fn put(&mut self, owner: u64, value: Value) -> Option<Ticket> {
        let free = self.all.iter().position(Option::is_none);
        let left = || {
            let is_left = |place: &Option<Owned<Value>>| {
                place.as_ref().is_some_and(|place| place.owner.is_none())
            };
            self.all.iter().position(is_left)
        };
        let index = if let Some(index) = free {
            index
        } else if self.all.len() < self.most {
            self.all.push(None);
            self.all.len() - 1
        } else {
            left()?
        };
        self.generation = (self.generation + 1) % (1 << (u32::BITS - INDEX_BITS));
        self.all[index] = Some(Owned {
            owner: Some(owner),
            generation: self.generation,
            value,
        });
        let index = u32::try_from(index).ok()?;
        Some(Ticket(self.generation << INDEX_BITS | index))
    }

    fn find(&mut self, owner: u64, ticket: Ticket) -> Option<&mut Option<Owned<Value>>> {
        let index = usize::try_from(ticket.0 % (1 << INDEX_BITS)).ok()?;
        let place = self.all.get_mut(index)?;
        let found = place.as_ref()?;
        let is_its = found.owner == Some(owner) && found.generation == ticket.0 >> INDEX_BITS;
        is_its.then_some(place)
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        self.all.iter().flatten().map(|place| &place.value)
    }

    fn values_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        self.all.iter_mut().flatten().map(|place| &mut place.value)
    }
}

impl<Chance: Random> Internet<Chance> {
    #[must_use]
    pub fn start(station: Station, mut random: Chance, now: Moment) -> Self {
        Self {
            station,
            leasing: Leasing::start(now),
            site: Site::start(&mut random),
            random,
            neighbors: Neighbors::default(),
            lookups: Places::new(MOST_LOOKUPS),
            connections: Places::new(MOST_CONNECTIONS),
            replies: [None; MOST_ANSWERS_WAITING],
            turn: 0,
        }
    }

    #[must_use]
    pub fn addresses(&self, now: Moment) -> Addresses {
        Addresses {
            v4: self.leasing.lease().map(|lease| lease.address),
            v6: self.site.wide(now),
        }
    }

    pub fn look_up(
        &mut self,
        owner: u64,
        name: Name,
        family: Family,
        now: Moment,
    ) -> Result<Ticket, Refused> {
        if self.name_servers(now).is_empty() {
            return Err(Refused::NoNetwork);
        }
        if self.lookups.count(owner) >= MOST_LOOKUPS_OF_ONE {
            return Err(Refused::TooMany);
        }
        self.lookups
            .put(owner, Lookup::start(name, family, now))
            .ok_or(Refused::TooMany)
    }

    pub fn take_answer(&mut self, owner: u64, ticket: Ticket) -> Option<dns::Answer> {
        let place = self.lookups.find(owner, ticket)?;
        let answer = *place.as_ref()?.value.answer()?;
        *place = None;
        Some(answer)
    }

    pub fn connect(&mut self, owner: u64, target: Target, now: Moment) -> Result<Ticket, Refused> {
        let Target {
            address,
            port,
            reach,
        } = target;
        let is_allowed = reach == Reach::NearbyToo || !self.is_near(address, now);
        if port == 0 || !is_allowed || !self.can_answer(address) {
            return Err(Refused::NotAllowed);
        }
        let from = self.source_for(address, now).ok_or(Refused::NoNetwork)?;
        self.next_hop(address, now).ok_or(Refused::NoNetwork)?;
        if self.connections.count(owner) >= MOST_CONNECTIONS_OF_ONE {
            return Err(Refused::TooMany);
        }
        let ports = Ports {
            from: self.free_port(),
            to: port,
        };
        let segment = if address.is_ipv4() {
            LARGEST_SEGMENT_V4
        } else {
            LARGEST_SEGMENT_V6
        };
        let open = Open {
            route: Route {
                from,
                to: address,
                protocol: Protocol::Tcp,
                hops: USUAL_HOPS,
            },
            connection: Box::new(Connection::new(ports, segment, self.random.four())),
        };
        self.connections.put(owner, open).ok_or(Refused::TooMany)
    }

    pub fn connection(&mut self, owner: u64, ticket: Ticket) -> Option<&mut Connection> {
        let place = self.connections.find(owner, ticket)?.as_mut()?;
        Some(&mut place.value.connection)
    }

    pub fn leave(&mut self, owner: u64, ticket: Ticket) {
        if let Some(place) = self.connections.find(owner, ticket) {
            leave(place);
        } else if let Some(place) = self.lookups.find(owner, ticket) {
            *place = None;
        }
    }

    pub fn leave_all(&mut self, owner: u64) {
        let is_its = |owned: Option<u64>| owned == Some(owner);
        for place in &mut self.connections.all {
            if place.as_ref().is_some_and(|open| is_its(open.owner)) {
                leave(place);
            }
        }
        for place in &mut self.lookups.all {
            place.take_if(|lookup| is_its(lookup.owner));
        }
    }

    #[must_use]
    pub fn wakes_at(&self, now: Moment) -> Option<Moment> {
        if self.replies.iter().any(Option::is_some) {
            return Some(now);
        }
        let asks = self.neighbors.wakes_at().is_some();
        let waits_for = |address| asks && self.way_to(address, now) == Way::NotKnownYet;
        let servers = self.name_servers(now);
        let lookups = self.lookups.values().map(|lookup| {
            let is_waiting = lookup.next_server(&servers).is_some_and(waits_for);
            lookup.wakes_at().filter(|at| !is_waiting || *at > now)
        });
        let connections = self.connections.values().map(|open| {
            let at = open.connection.wakes_at(now);
            at.filter(|at| *at > now || !waits_for(open.route.to))
        });
        earliest(
            [
                self.leasing.wakes_at(),
                self.site.wakes_at(now),
                self.neighbors.wakes_at(),
            ]
            .into_iter()
            .chain(lookups)
            .chain(connections),
        )
    }

    pub fn receive(&mut self, frame: &[u8], now: Moment) {
        let Some(frame) = Frame::decode(frame) else {
            return;
        };
        let is_for_a_group = frame.to.0.starts_with(&[0x33, 0x33]);
        if frame.to != self.station && frame.to != Station::EVERYONE && !is_for_a_group {
            return;
        }
        if frame.kind == Kind::Arp {
            if let Some(packet) = arp::Packet::decode(frame.contents) {
                self.receive_arp(&packet, now);
            }
            return;
        }
        let Some(packet) = Packet::decode(frame.kind, frame.contents) else {
            return;
        };
        let is_own = self.is_own(packet.route.to);
        match packet.route.protocol {
            Protocol::IcmpV6 => self.receive_neighbor(&packet, now),
            Protocol::Udp => self.receive_datagram(&packet, is_own, now),
            Protocol::Tcp if is_own && frame.to == self.station => {
                self.receive_segment(&packet, now);
            }
            Protocol::Tcp => {}
        }
    }

    fn receive_arp(&mut self, packet: &arp::Packet, now: Moment) {
        let own = self.leasing.lease().map(|lease| lease.address);
        match packet.purpose {
            arp::Purpose::Answer { to } if to == self.station && Some(packet.about) == own => {
                self.neighbors
                    .learn(packet.address.into(), packet.station, now);
            }
            arp::Purpose::Ask if Some(packet.about) == own => self.reply(Reply::Arp {
                to: packet.station,
                address: packet.address,
            }),
            arp::Purpose::Answer { .. } | arp::Purpose::Ask => {}
        }
    }

    fn receive_neighbor(&mut self, packet: &Packet<'_>, now: Moment) {
        let (IpAddr::V6(from), IpAddr::V6(to)) = (packet.route.from, packet.route.to) else {
            return;
        };
        match Message::decode(packet) {
            Some(Message::Router(router)) if to == EVERYONE || self.site.is_own(to) => {
                self.site.learn(from, &router, now, &mut self.random);
                if self.site.router(now) == Some(from)
                    && let Some(station) = router.station
                {
                    self.neighbors.introduce(from.into(), station, now);
                }
            }
            Some(Message::Ask { about, station }) => {
                if from.is_unspecified() {
                    self.site.object(about, &mut self.random);
                }
                if !self.site.is_own(about) {
                    return;
                }
                let (to, station) = match station {
                    Some(station) => (from, station),
                    None if from.is_unspecified() => (EVERYONE, station_of_group(EVERYONE)),
                    None => match self.neighbors.way_to(from.into()) {
                        Way::To(station) => (from, station),
                        Way::NotKnownYet | Way::Nowhere => return,
                    },
                };
                self.reply(Reply::Neighbor {
                    to,
                    station,
                    about,
                    was_asked: !from.is_unspecified(),
                });
            }
            Some(Message::Answer { about, station, .. }) => {
                self.site.object(about, &mut self.random);
                if let Some(station) = station {
                    self.neighbors.learn(about.into(), station, now);
                }
            }
            _ => {}
        }
    }

    fn receive_datagram(&mut self, packet: &Packet<'_>, is_own: bool, now: Moment) {
        let Some(datagram) = Datagram::decode(packet) else {
            return;
        };
        let ports = datagram.ports;
        let is_about_lease =
            packet.route.to.is_ipv4() && (ports.from, ports.to) == (SERVER_PORT, CLIENT_PORT);
        if is_about_lease {
            let before = self.leasing.lease().map(|lease| lease.address);
            let answer = self
                .leasing
                .number()
                .and_then(|number| dhcp::Answer::decode(self.station, number, datagram.contents));
            if let Some(answer) = answer {
                self.leasing.receive(&answer, now);
                self.leave_old_address(before);
            }
        } else if is_own {
            for lookup in self.lookups.values_mut() {
                lookup.receive(packet.route.from, ports, datagram.contents, now);
            }
        }
    }

    fn receive_segment(&mut self, packet: &Packet<'_>, now: Moment) {
        let Some(segment) = Segment::decode(packet) else {
            return;
        };
        let is_meant = |open: &&mut Open| {
            let ports = open.connection.ports();
            open.route.from == packet.route.to
                && open.route.to == packet.route.from
                && (ports.from, ports.to) == (segment.ports.to, segment.ports.from)
        };
        if let Some(open) = self.connections.values_mut().find(is_meant) {
            open.connection.receive(&segment, now);
        }
    }

    pub fn next_frame(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        self.send_reply(room)
            .or_else(|| self.send_about_lease(now, room))
            .or_else(|| self.send_about_site(now, room))
            .or_else(|| self.send_question_about_neighbor(now, room))
            .or_else(|| self.send_lookup(now, room))
            .or_else(|| self.send_segment(now, room))
            .or_else(|| self.send_question_about_neighbor(now, room))
    }

    fn send_reply(&mut self, room: &mut [u8]) -> Option<usize> {
        let reply = self.replies.iter_mut().find_map(Option::take)?;
        match reply {
            Reply::Arp { to, address } => {
                let packet = arp::Packet {
                    purpose: arp::Purpose::Answer { to },
                    station: self.station,
                    address: self.leasing.lease()?.address,
                    about: address,
                };
                self.wrap(to, Kind::Arp, room, |room| packet.encode(room))
            }
            Reply::Neighbor {
                to,
                station,
                about,
                was_asked,
            } => {
                let message = Message::Answer {
                    about,
                    station: Some(self.station),
                    was_asked,
                };
                self.wrap(station, Kind::V6, room, |room| {
                    message.encode(about, to, room)
                })
            }
        }
    }

    fn send_about_lease(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        let before = self.leasing.lease().copied();
        let sent = self.leasing.next_request(now, &mut self.random);
        self.leave_old_address(before.map(|lease| lease.address));
        let sent = sent?;
        let server = before.filter(|_| sent.to_server_only).and_then(|lease| {
            let hop = next_hop_v4(&lease, lease.server)?;
            match self.neighbors.use_way_to(hop.into(), now) {
                Way::To(station) => Some((lease.server, station)),
                Way::NotKnownYet | Way::Nowhere => None,
            }
        });
        let (to, station) = server.unwrap_or((Ipv4Addr::BROADCAST, Station::EVERYONE));
        let from = self
            .leasing
            .lease()
            .map_or(Ipv4Addr::UNSPECIFIED, |lease| lease.address);
        let mut contents = [0; dhcp::REQUEST_BYTES];
        sent.request
            .encode(self.station, sent.number, &mut contents)?;
        let datagram = Datagram {
            ports: Ports {
                from: CLIENT_PORT,
                to: SERVER_PORT,
            },
            contents: &contents,
        };
        let route = Route {
            from: from.into(),
            to: to.into(),
            protocol: Protocol::Udp,
            hops: USUAL_HOPS,
        };
        self.wrap(station, Kind::V4, room, |room| datagram.encode(route, room))
    }

    fn send_about_site(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        let (message, from, to) = match self.site.next_question(now)? {
            Question::IsTaken(about) => (
                Message::Ask {
                    about,
                    station: None,
                },
                Ipv6Addr::UNSPECIFIED,
                group_of(about),
            ),
            Question::WhoRoutes(from) => (
                Message::AskRouters {
                    station: Some(self.station),
                },
                from,
                EVERY_ROUTER,
            ),
        };
        self.wrap(station_of_group(to), Kind::V6, room, |room| {
            message.encode(from, to, room)
        })
    }

    fn send_question_about_neighbor(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        loop {
            let (address, known) = self.neighbors.next_question(now)?;
            let sent = match (address, self.source_for(address, now)) {
                (IpAddr::V4(about), Some(IpAddr::V4(from))) => {
                    let packet = arp::Packet {
                        purpose: arp::Purpose::Ask,
                        station: self.station,
                        address: from,
                        about,
                    };
                    let to = known.unwrap_or(Station::EVERYONE);
                    self.wrap(to, Kind::Arp, room, |room| packet.encode(room))
                }
                (IpAddr::V6(about), Some(IpAddr::V6(from))) => {
                    let message = Message::Ask {
                        about,
                        station: Some(self.station),
                    };
                    let group = group_of(about);
                    let (to, station) =
                        known.map_or((group, station_of_group(group)), |known| (about, known));
                    self.wrap(station, Kind::V6, room, |room| {
                        message.encode(from, to, room)
                    })
                }
                _ => None,
            };
            if sent.is_some() {
                return sent;
            }
        }
    }

    fn send_lookup(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        let servers = self.name_servers(now);
        let is_due = |lookup: &Lookup| lookup.wakes_at().is_some_and(|at| at <= now);
        for place in 0..self.lookups.all.len() {
            if !self.lookups.all[place]
                .as_ref()
                .is_some_and(|lookup| is_due(&lookup.value))
            {
                continue;
            }
            let server = self.lookups.all[place]
                .as_ref()
                .and_then(|lookup| lookup.value.next_server(&servers));
            let way = server.and_then(|server| self.use_way_to(server, now));
            if way == Some(Way::NotKnownYet) {
                continue;
            }
            let Some(lookup) = self.lookups.all[place].as_mut() else {
                continue;
            };
            let question = lookup.value.next_question(&servers, now, &mut self.random);
            let Some((server, ports, question)) = question else {
                continue;
            };
            let (Some(Way::To(station)), Some(from)) = (way, self.source_for(server, now)) else {
                continue;
            };
            let mut contents = [0; LONGEST_QUESTION];
            let used = question.encode(&mut contents)?;
            let datagram = Datagram {
                ports,
                contents: &contents[..used],
            };
            let route = Route {
                from,
                to: server,
                protocol: Protocol::Udp,
                hops: USUAL_HOPS,
            };
            return self.wrap(station, kind_of(server), room, |room| {
                datagram.encode(route, room)
            });
        }
        None
    }

    fn send_segment(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        let count = self.connections.all.len();
        let mut contents = [0; LARGEST_SEGMENT_V4 as usize];
        for step in 0..count {
            let place = (self.turn + step) % count;
            let Some(open) = self.connections.all[place].as_ref() else {
                continue;
            };
            let route = open.value.route;
            if open
                .value
                .connection
                .wakes_at(now)
                .is_none_or(|at| at > now)
            {
                self.clear_if_done(place);
                continue;
            }
            let way = self.use_way_to(route.to, now).unwrap_or(Way::Nowhere);
            if way == Way::NotKnownYet {
                continue;
            }
            let Some(open) = self.connections.all[place].as_mut() else {
                continue;
            };
            let segment = open.value.connection.next_segment(now, &mut contents);
            let sent = match (segment, way) {
                (Some(segment), Way::To(station)) => {
                    self.wrap(station, kind_of(route.to), room, |room| {
                        segment.encode(route, room)
                    })
                }
                _ => None,
            };
            self.clear_if_done(place);
            if sent.is_some() {
                self.turn = (place + 1) % count;
                return sent;
            }
        }
        None
    }

    fn clear_if_done(&mut self, place: usize) {
        self.connections.all[place]
            .take_if(|open| open.owner.is_none() && open.value.connection.is_done());
    }

    fn wrap(
        &self,
        to: Station,
        kind: Kind,
        room: &mut [u8],
        write: impl FnOnce(&mut [u8]) -> Option<usize>,
    ) -> Option<usize> {
        let (place, rest) = room.split_first_chunk_mut::<HEADER_BYTES>()?;
        *place = header(to, self.station, kind);
        Some(HEADER_BYTES + write(rest)?)
    }

    fn reply(&mut self, reply: Reply) {
        if let Some(place) = self.replies.iter_mut().find(|place| place.is_none()) {
            *place = Some(reply);
        }
    }

    fn leave_old_address(&mut self, before: Option<Ipv4Addr>) {
        let Some(before) = before else {
            return;
        };
        if self.leasing.lease().map(|lease| lease.address) != Some(before) {
            for open in self.connections.values_mut() {
                if open.route.from == IpAddr::V4(before) {
                    open.connection.abandon();
                }
            }
        }
    }

    fn free_port(&mut self) -> u16 {
        loop {
            let port = self.random.port();
            let is_used = |open: &Open| open.connection.ports().from == port;
            if !self.connections.values().any(is_used) {
                return port;
            }
        }
    }

    fn is_own(&self, address: IpAddr) -> bool {
        match address {
            IpAddr::V4(address) => self
                .leasing
                .lease()
                .is_some_and(|lease| lease.address == address),
            IpAddr::V6(address) => self.site.is_own(address),
        }
    }

    fn can_answer(&self, address: IpAddr) -> bool {
        let can_send = match address {
            IpAddr::V4(address) => crate::ip::can_send_v4(address),
            IpAddr::V6(address) => crate::ip::can_send_v6(address),
        };
        can_send && !self.is_own(address)
    }

    fn is_near(&self, address: IpAddr, now: Moment) -> bool {
        match address {
            IpAddr::V4(address) => {
                address.is_private()
                    || address.is_link_local()
                    || self
                        .leasing
                        .lease()
                        .is_some_and(|lease| lease.is_on_this_network(address))
            }
            IpAddr::V6(address) => address.is_unique_local() || self.site.is_near(address, now),
        }
    }

    fn name_servers(&self, now: Moment) -> Vec<IpAddr> {
        let of_lease = self.leasing.lease().map(|lease| lease.name_servers);
        let of_lease = of_lease.into_iter().flatten().flatten();
        let all = of_lease
            .map(IpAddr::V4)
            .chain(self.site.name_servers(now).map(IpAddr::V6));
        all.filter(|server| !self.is_own(*server) && self.next_hop(*server, now).is_some())
            .collect()
    }

    fn source_for(&self, address: IpAddr, now: Moment) -> Option<IpAddr> {
        match address {
            IpAddr::V4(_) => self.leasing.lease().map(|lease| lease.address.into()),
            IpAddr::V6(address) if address.is_unicast_link_local() => {
                self.site.link().map(IpAddr::V6)
            }
            IpAddr::V6(_) => self.site.wide(now).map(IpAddr::V6),
        }
    }

    fn next_hop(&self, address: IpAddr, now: Moment) -> Option<IpAddr> {
        match address {
            IpAddr::V4(address) => next_hop_v4(self.leasing.lease()?, address).map(IpAddr::V4),
            IpAddr::V6(address) => {
                self.source_for(address.into(), now)?;
                if self.site.is_near(address, now) {
                    Some(address.into())
                } else {
                    self.site.router(now).map(IpAddr::V6)
                }
            }
        }
    }

    fn way_to(&self, address: IpAddr, now: Moment) -> Way {
        self.next_hop(address, now)
            .map_or(Way::Nowhere, |hop| self.neighbors.way_to(hop))
    }

    fn use_way_to(&mut self, address: IpAddr, now: Moment) -> Option<Way> {
        let hop = self.next_hop(address, now)?;
        Some(self.neighbors.use_way_to(hop, now))
    }
}

fn leave(place: &mut Option<Owned<Open>>) {
    if let Some(open) = place {
        open.owner = None;
        let connection = &mut open.value.connection;
        if !connection.is_finishing() || connection.phase() == Phase::Starting {
            connection.abandon();
        }
        if connection.is_done() {
            *place = None;
        }
    }
}

fn next_hop_v4(lease: &Lease, address: Ipv4Addr) -> Option<Ipv4Addr> {
    if lease.is_on_this_network(address) {
        return Some(address);
    }
    lease
        .router
        .filter(|router| lease.is_on_this_network(*router))
}

const fn kind_of(address: IpAddr) -> Kind {
    match address {
        IpAddr::V4(_) => Kind::V4,
        IpAddr::V6(_) => Kind::V6,
    }
}
