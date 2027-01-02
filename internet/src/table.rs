use crate::ethernet::Station;
use crate::time::{Milliseconds, Moment, earliest};
use core::net::IpAddr;

pub const MOST_NEIGHBORS: usize = 8;

const TRIES: u8 = 3;
const WAIT: Milliseconds = 1_000;
const TRUSTED_FOR: Milliseconds = 60_000;
const SILENT_FOR: Milliseconds = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    To(Station),
    NotKnownYet,
    Nowhere,
}

#[derive(Clone, Copy, Debug)]
struct Asking {
    tries: u8,
    next_at: Moment,
}

#[derive(Clone, Copy, Debug)]
struct Neighbor {
    address: IpAddr,
    station: Option<Station>,
    asking: Option<Asking>,
    changed_at: Moment,
}

#[derive(Clone, Debug, Default)]
pub struct Neighbors([Option<Neighbor>; MOST_NEIGHBORS]);

impl Neighbors {
    #[must_use]
    pub fn way_to(&self, address: IpAddr) -> Way {
        match self.find(address) {
            Some(Neighbor {
                station: Some(station),
                ..
            }) => Way::To(*station),
            None
            | Some(Neighbor {
                asking: Some(_), ..
            }) => Way::NotKnownYet,
            Some(_) => Way::Nowhere,
        }
    }

    pub fn use_way_to(&mut self, address: IpAddr, now: Moment) -> Way {
        let Some(neighbor) = self
            .0
            .iter_mut()
            .flatten()
            .find(|one| one.address == address)
        else {
            self.put(Neighbor {
                address,
                station: None,
                asking: Some(Asking::start(now)),
                changed_at: now,
            });
            return Way::NotKnownYet;
        };
        let waits = if neighbor.station.is_some() {
            TRUSTED_FOR
        } else {
            SILENT_FOR
        };
        if neighbor.asking.is_none() && now.since(neighbor.changed_at) >= waits {
            neighbor.asking = Some(Asking::start(now));
        }
        self.way_to(address)
    }

    pub fn learn(&mut self, address: IpAddr, station: Station, now: Moment) {
        if let Some(neighbor) = self
            .0
            .iter_mut()
            .flatten()
            .find(|one| one.address == address)
            && neighbor.asking.is_some()
        {
            neighbor.station = Some(station);
            neighbor.asking = None;
            neighbor.changed_at = now;
        }
    }

    pub fn introduce(&mut self, address: IpAddr, station: Station, now: Moment) {
        if self.find(address).is_none() {
            self.put(Neighbor {
                address,
                station: Some(station),
                asking: None,
                changed_at: now,
            });
        } else {
            self.learn(address, station, now);
        }
    }

    pub fn next_question(&mut self, now: Moment) -> Option<(IpAddr, Option<Station>)> {
        for neighbor in self.0.iter_mut().flatten() {
            let Some(asking) = &mut neighbor.asking else {
                continue;
            };
            if asking.next_at > now {
                continue;
            }
            if asking.tries >= TRIES {
                neighbor.asking = None;
                neighbor.station = None;
                neighbor.changed_at = now;
                continue;
            }
            asking.tries += 1;
            asking.next_at = now.after(WAIT);
            let known = neighbor.station.filter(|_| asking.tries < TRIES);
            return Some((neighbor.address, known));
        }
        None
    }

    #[must_use]
    pub fn wakes_at(&self) -> Option<Moment> {
        let asking = |neighbor: &Neighbor| neighbor.asking.map(|asking| asking.next_at);
        earliest(self.0.iter().flatten().map(asking))
    }

    fn find(&self, address: IpAddr) -> Option<&Neighbor> {
        self.0.iter().flatten().find(|one| one.address == address)
    }

    fn put(&mut self, neighbor: Neighbor) {
        let oldest = self
            .0
            .iter_mut()
            .min_by_key(|place| place.map(|neighbor| neighbor.changed_at));
        if let Some(place) = oldest {
            *place = Some(neighbor);
        }
    }
}

impl Asking {
    const fn start(now: Moment) -> Self {
        Self {
            tries: 0,
            next_at: now,
        }
    }
}
