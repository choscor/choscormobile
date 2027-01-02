use crate::heap::Value;
use alloc::vec;
use alloc::vec::Vec;

const EMPTY: u32 = u32::MAX;

#[derive(Default)]
pub struct Table {
    entries: Vec<Option<(Value, Value)>>,
    hashes: Vec<u32>,
    numbers: Vec<usize>,
    next: usize,
    spots: Vec<u32>,
    count: usize,
}

impl Table {
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.entries.len() * 40 + self.spots.len() * 4
    }

    const fn spot(&self, hash: u32) -> usize {
        hash as usize & (self.spots.len() - 1)
    }

    fn find(&self, hash: u32, is_same: impl Fn(Value) -> bool) -> Option<usize> {
        if self.spots.is_empty() {
            return None;
        }
        let mut spot = self.spot(hash);
        loop {
            let place = self.spots[spot];
            if place == EMPTY {
                return None;
            }
            let place = place as usize;
            if self.hashes[place] == hash
                && self.entries[place].is_some_and(|(key, _)| is_same(key))
            {
                return Some(place);
            }
            spot = (spot + 1) & (self.spots.len() - 1);
        }
    }

    #[must_use]
    pub fn get(&self, hash: u32, is_same: impl Fn(Value) -> bool) -> Option<Value> {
        let place = self.find(hash, is_same)?;
        self.entries[place].map(|(_, value)| value)
    }

    pub fn set(&mut self, hash: u32, key: Value, value: Value, is_same: impl Fn(Value) -> bool) {
        if let Some(place) = self.find(hash, is_same) {
            if let Some((_, old)) = &mut self.entries[place] {
                *old = value;
            }
            return;
        }
        if (self.entries.len() + 1) * 2 > self.spots.len() {
            if self.count * 2 < self.entries.len() {
                self.keep_only(|_| true);
            }
            self.rebuild(self.spots.len().max(4) * 2);
        }
        let place = u32::try_from(self.entries.len()).unwrap_or(0);
        self.entries.push(Some((key, value)));
        self.hashes.push(hash);
        self.numbers.push(self.next);
        self.next += 1;
        self.place(hash, place);
        self.count += 1;
    }

    fn place(&mut self, hash: u32, place: u32) {
        let mut spot = self.spot(hash);
        while self.spots[spot] != EMPTY {
            spot = (spot + 1) & (self.spots.len() - 1);
        }
        self.spots[spot] = place;
    }

    fn rebuild(&mut self, size: usize) {
        self.spots = vec![EMPTY; size];
        for place in 0..self.entries.len() {
            self.place(self.hashes[place], u32::try_from(place).unwrap_or(0));
        }
    }

    pub fn remove(&mut self, hash: u32, is_same: impl Fn(Value) -> bool) -> bool {
        let Some(place) = self.find(hash, is_same) else {
            return false;
        };
        self.entries[place] = None;
        self.count -= 1;
        true
    }

    pub fn clear(&mut self) {
        self.entries.fill(None);
        self.count = 0;
    }

    #[must_use]
    pub fn after(&self, number: usize) -> Option<(usize, Value, Value)> {
        let mut place = if self.numbers.get(number) == Some(&number) {
            number
        } else {
            self.numbers.partition_point(|known| *known < number)
        };
        while let Some(entry) = self.entries.get(place) {
            if let Some((key, value)) = entry {
                return Some((self.numbers[place] + 1, *key, *value));
            }
            place += 1;
        }
        None
    }

    pub fn pairs(&self) -> impl Iterator<Item = (Value, Value)> + '_ {
        self.entries.iter().copied().flatten()
    }

    pub fn keep_only(&mut self, is_kept: impl Fn(Value) -> bool) {
        let old = core::mem::take(&mut self.entries);
        let hashes = core::mem::take(&mut self.hashes);
        let numbers = core::mem::take(&mut self.numbers);
        for (entry, (hash, number)) in old.into_iter().zip(hashes.into_iter().zip(numbers)) {
            if entry.is_some_and(|(key, _)| is_kept(key)) {
                self.entries.push(entry);
                self.hashes.push(hash);
                self.numbers.push(number);
            }
        }
        self.count = self.entries.len();
        let size = (self.count * 4).next_power_of_two().max(8);
        self.rebuild(size);
    }
}
