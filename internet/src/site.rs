use crate::neighbors::{MOST_NAME_SERVERS, Prefix, Router};
use crate::random::Random;
use crate::time::{Milliseconds, Moment};
use core::net::Ipv6Addr;

const SECOND: Milliseconds = 1_000;
const MOST_TAKEN: u8 = 3;
const MOST_QUESTIONS: u8 = 3;
const WAIT_FOR_OBJECTION: Milliseconds = SECOND;
const WAIT_FOR_ROUTER: Milliseconds = 4 * SECOND;
const LINK: [u8; 8] = [0xFE, 0x80, 0, 0, 0, 0, 0, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    ToSend,
    WaitsUntil(Moment),
    Passed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Own {
    address: Ipv6Addr,
    check: Check,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Until<Value> {
    value: Value,
    end: Moment,
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    link: Option<Own>,
    wide: Option<Own>,
    prefix: Option<Until<Prefix>>,
    router: Option<Until<Ipv6Addr>>,
    name_servers: Option<Until<[Option<Ipv6Addr>; MOST_NAME_SERVERS]>>,
    taken: u8,
    questions: u8,
    asks_at: Option<Moment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    IsTaken(Ipv6Addr),
    WhoRoutes(Ipv6Addr),
}

impl Site {
    #[must_use]
    pub fn start(random: &mut impl Random) -> Self {
        Self {
            link: Some(Own::new(LINK, random)),
            wide: None,
            prefix: None,
            router: None,
            name_servers: None,
            taken: 0,
            questions: 0,
            asks_at: None,
        }
    }

    #[must_use]
    pub fn link(&self) -> Option<Ipv6Addr> {
        self.link.and_then(Own::usable)
    }

    #[must_use]
    pub fn wide(&self, now: Moment) -> Option<Ipv6Addr> {
        self.prefix.and_then(|prefix| prefix.at(now))?;
        self.wide.and_then(Own::usable)
    }

    #[must_use]
    pub fn router(&self, now: Moment) -> Option<Ipv6Addr> {
        self.router.and_then(|router| router.at(now))
    }

    pub fn name_servers(&self, now: Moment) -> impl Iterator<Item = Ipv6Addr> + use<> {
        let servers = self.name_servers.and_then(|servers| servers.at(now));
        servers.into_iter().flatten().flatten()
    }

    #[must_use]
    pub fn is_near(&self, address: Ipv6Addr, now: Moment) -> bool {
        let is_in = |prefix: Prefix| {
            prefix.is_on_this_network && address.octets().starts_with(&prefix.first_half)
        };
        address.is_unicast_link_local()
            || self
                .prefix
                .and_then(|prefix| prefix.at(now))
                .is_some_and(is_in)
    }

    #[must_use]
    pub fn is_own(&self, address: Ipv6Addr) -> bool {
        [self.link, self.wide]
            .into_iter()
            .flatten()
            .any(|own| own.usable() == Some(address))
    }

    pub fn object(&mut self, address: Ipv6Addr, random: &mut impl Random) {
        let is_checked = |own: &Option<Own>| {
            own.is_some_and(|own| own.address == address && own.check != Check::Passed)
        };
        let (place, half) = if is_checked(&self.link) {
            (&mut self.link, LINK)
        } else if is_checked(&self.wide)
            && let Some(prefix) = self.prefix
        {
            (&mut self.wide, prefix.value.first_half)
        } else {
            return;
        };
        self.taken += 1;
        *place = (self.taken < MOST_TAKEN).then(|| Own::new(half, random));
    }

    pub fn learn(
        &mut self,
        from: Ipv6Addr,
        router: &Router,
        now: Moment,
        random: &mut impl Random,
    ) {
        if self.link().is_none() {
            return;
        }
        let end = |seconds: u32| now.after(Milliseconds::from(seconds) * SECOND);
        let current = self.router(now);
        if router.seconds > 0 && current.is_none_or(|current| current == from) {
            self.router = Some(Until {
                value: from,
                end: end(router.seconds.into()),
            });
            self.asks_at = None;
        } else if current == Some(from) {
            self.router = None;
        } else {
            return;
        }
        if router.name_servers[0].is_some() {
            self.name_servers = Some(Until {
                value: router.name_servers,
                end: end(router.name_server_seconds),
            });
        }
        let Some(prefix) = router.prefix.filter(|prefix| prefix.gives_addresses) else {
            return;
        };
        let known = self.prefix.and_then(|prefix| prefix.at(now));
        let is_same = known.is_some_and(|known| known.first_half == prefix.first_half);
        if is_same || (known.is_none() && prefix.seconds > 0) {
            self.prefix = Some(Until {
                value: prefix,
                end: end(prefix.seconds),
            });
        }
        if !is_same && known.is_none() && prefix.seconds > 0 && self.taken < MOST_TAKEN {
            self.wide = Some(Own::new(prefix.first_half, random));
        }
    }

    pub fn next_question(&mut self, now: Moment) -> Option<Question> {
        for own in [&mut self.link, &mut self.wide].into_iter().flatten() {
            match own.check {
                Check::ToSend => {
                    own.check = Check::WaitsUntil(now.after(WAIT_FOR_OBJECTION));
                    return Some(Question::IsTaken(own.address));
                }
                Check::WaitsUntil(end) if end <= now => {
                    own.check = Check::Passed;
                    if self.questions == 0 {
                        self.asks_at = Some(now);
                    }
                }
                Check::WaitsUntil(_) | Check::Passed => {}
            }
        }
        if self.asks_at.is_none_or(|at| at > now) {
            return None;
        }
        self.questions += 1;
        self.asks_at = (self.questions < MOST_QUESTIONS).then(|| now.after(WAIT_FOR_ROUTER));
        self.link().map(Question::WhoRoutes)
    }

    #[must_use]
    pub fn wakes_at(&self, now: Moment) -> Option<Moment> {
        let of_check = |own: Option<Own>| match own?.check {
            Check::ToSend => Some(now),
            Check::WaitsUntil(end) => Some(end),
            Check::Passed => None,
        };
        crate::time::earliest([of_check(self.link), of_check(self.wide), self.asks_at])
    }
}

impl Own {
    fn new(first_half: [u8; 8], random: &mut impl Random) -> Self {
        let mut octets = [0; 16];
        octets[..8].copy_from_slice(&first_half);
        octets[8..].copy_from_slice(&random.next().to_le_bytes());
        Self {
            address: octets.into(),
            check: Check::ToSend,
        }
    }

    fn usable(self) -> Option<Ipv6Addr> {
        (self.check == Check::Passed).then_some(self.address)
    }
}

impl<Value> Until<Value> {
    fn at(self, now: Moment) -> Option<Value> {
        (now < self.end).then_some(self.value)
    }
}
