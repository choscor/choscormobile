use crate::letters::Letters;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Atom(u32);

const INDEX: u32 = 0x8000_0000;
const EMPTY: u32 = u32::MAX;
const REMOVED: u32 = u32::MAX - 1;

enum Kind {
    Text,
    Symbol { is_private: bool },
    Free,
}

struct Entry {
    letters: Letters,
    hash: u32,
    kind: Kind,
    is_kept: Cell<bool>,
    is_pinned: bool,
}

pub struct Atoms {
    entries: Vec<Entry>,
    table: Vec<u32>,
    used: usize,
    free: Vec<u32>,
    fixed: usize,
    pub is_pinning: bool,
}

impl Atom {
    #[must_use]
    pub const fn fixed(place: u32) -> Self {
        Self(place)
    }

    #[must_use]
    pub const fn of_index(index: u32) -> Option<Self> {
        if index < INDEX {
            Some(Self(index | INDEX))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn index(self) -> Option<u32> {
        if self.0 & INDEX == 0 {
            None
        } else {
            Some(self.0 & !INDEX)
        }
    }

    #[must_use]
    pub const fn number(self) -> u32 {
        self.0
    }

    const fn place(self) -> usize {
        self.0 as usize
    }
}

impl Default for Atoms {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            table: vec![EMPTY; 4096],
            used: 0,
            free: Vec::new(),
            fixed: 0,
            is_pinning: false,
        }
    }
}

impl Atoms {
    pub const fn fix(&mut self) {
        self.fixed = self.entries.len();
    }

    pub fn intern(&mut self, text: &str) -> Atom {
        self.intern_letters(&Letters::of(text))
    }

    pub fn intern_letters(&mut self, letters: &Letters) -> Atom {
        if let Some(atom) = letters.index().and_then(Atom::of_index) {
            return atom;
        }
        let hash = letters.hash();
        let mask = self.table.len() - 1;
        let mut spot = hash as usize & mask;
        loop {
            match self.table[spot] {
                EMPTY => break,
                REMOVED => {}
                place => {
                    let entry = &mut self.entries[place as usize];
                    if entry.hash == hash && entry.letters == *letters {
                        entry.is_pinned |= self.is_pinning;
                        return Atom(place);
                    }
                }
            }
            spot = (spot + 1) & mask;
        }
        let atom = self.add(Entry {
            letters: letters.clone(),
            hash,
            kind: Kind::Text,
            is_kept: Cell::new(false),
            is_pinned: self.is_pinning,
        });
        self.table[spot] = atom.0;
        self.used += 1;
        if self.used * 2 > self.table.len() {
            self.rebuild(self.table.len() * 2);
        }
        atom
    }

    fn add(&mut self, entry: Entry) -> Atom {
        if let Some(place) = self.free.pop() {
            self.entries[place as usize] = entry;
            return Atom(place);
        }
        self.entries.push(entry);
        Atom(u32::try_from(self.entries.len() - 1).unwrap_or(0))
    }

    fn rebuild(&mut self, size: usize) {
        self.table = vec![EMPTY; size];
        self.used = 0;
        for (place, entry) in (0_u32..).zip(&self.entries) {
            if matches!(entry.kind, Kind::Text) {
                let mut spot = entry.hash as usize & (size - 1);
                while self.table[spot] != EMPTY {
                    spot = (spot + 1) & (size - 1);
                }
                self.table[spot] = place;
                self.used += 1;
            }
        }
    }

    pub fn symbol(&mut self, description: Letters, is_private: bool) -> Atom {
        self.add(Entry {
            letters: description,
            hash: 0,
            kind: Kind::Symbol { is_private },
            is_kept: Cell::new(false),
            is_pinned: self.is_pinning,
        })
    }

    #[must_use]
    pub fn is_symbol(&self, atom: Atom) -> bool {
        atom.index().is_none() && matches!(self.entries[atom.place()].kind, Kind::Symbol { .. })
    }

    #[must_use]
    pub fn is_private(&self, atom: Atom) -> bool {
        atom.index().is_none()
            && matches!(
                self.entries[atom.place()].kind,
                Kind::Symbol { is_private: true }
            )
    }

    pub fn unname(&mut self, symbol: Atom) {
        self.entries[symbol.place()].hash = 1;
    }

    #[must_use]
    pub fn is_unnamed(&self, symbol: Atom) -> bool {
        self.is_symbol(symbol) && self.entries[symbol.place()].hash == 1
    }

    #[must_use]
    pub fn letters(&self, atom: Atom) -> Letters {
        atom.index().map_or_else(
            || self.entries[atom.place()].letters.clone(),
            |index| Letters::of(&alloc::format!("{index}")),
        )
    }

    pub fn keep(&self, atom: Atom) {
        if atom.index().is_none() {
            self.entries[atom.place()].is_kept.set(true);
        }
    }

    pub fn sweep(&mut self) {
        let mut has_freed = false;
        for (place, entry) in (0_u32..).zip(&mut self.entries).skip(self.fixed) {
            if !entry.is_kept.get() && !entry.is_pinned && !matches!(entry.kind, Kind::Free) {
                entry.kind = Kind::Free;
                entry.letters = Letters::narrow(&[]);
                self.free.push(place);
                has_freed = true;
            }
            entry.is_kept.set(false);
        }
        if has_freed {
            self.rebuild(self.table.len());
        }
    }
}
