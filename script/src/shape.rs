use crate::atoms::{Atom, Atoms};
use crate::heap::{ObjectRef, ShapeRef};
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flags(pub u8);

impl Flags {
    pub const WRITABLE: Self = Self(1);
    pub const LISTED: Self = Self(2);
    pub const OPEN: Self = Self(4);
    pub const ACCESSOR: Self = Self(8);
    pub const ALL: Self = Self(7);
    pub const HIDDEN: Self = Self(5);
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub const fn with(self, other: Self, is_on: bool) -> Self {
        if is_on {
            Self(self.0 | other.0)
        } else {
            Self(self.0 & !other.0)
        }
    }

    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

const MOST_WALKED: usize = 8;
const MOST_SHARED: u32 = 64;
const EMPTY: u32 = u32::MAX;

#[derive(Clone, Default)]
struct Table {
    keys: Vec<(Atom, Flags)>,
    spots: Vec<u32>,
}

struct Shape {
    prototype: Option<ObjectRef>,
    table: Rc<RefCell<Table>>,
    count: u32,
    is_own: bool,
    next: Vec<(Atom, Flags, ShapeRef)>,
    is_kept: bool,
    is_free: bool,
}

#[derive(Default)]
pub struct Shapes {
    all: Vec<Shape>,
    free: Vec<u32>,
    roots: BTreeMap<Option<ObjectRef>, ShapeRef>,
    waiting: Vec<ShapeRef>,
    pub epoch: u32,
    pub sweeps: u32,
}

const fn spot_of(name: Atom, size: usize) -> usize {
    (name.number().wrapping_mul(0x9E37_79B1) >> 7) as usize & (size - 1)
}

impl Table {
    fn find(&self, name: Atom, count: u32) -> Option<u32> {
        if self.keys.len() <= MOST_WALKED {
            let keys = self.keys.iter().take(count as usize);
            let found = keys.enumerate().find(|(_, (key, _))| *key == name);
            return found.and_then(|(place, _)| u32::try_from(place).ok());
        }
        let mut spot = spot_of(name, self.spots.len());
        loop {
            let place = self.spots[spot];
            if place == EMPTY {
                return None;
            }
            if self.keys[place as usize].0 == name {
                return (place < count).then_some(place);
            }
            spot = (spot + 1) & (self.spots.len() - 1);
        }
    }

    fn index(&mut self, from: usize) {
        if self.keys.len() <= MOST_WALKED {
            self.spots.clear();
            return;
        }
        let mut from = from;
        if self.keys.len() * 2 > self.spots.len() {
            let size = (self.keys.len() * 4).next_power_of_two();
            self.spots = vec![EMPTY; size];
            from = 0;
        }
        for place in from..self.keys.len() {
            let mut spot = spot_of(self.keys[place].0, self.spots.len());
            while self.spots[spot] != EMPTY {
                spot = (spot + 1) & (self.spots.len() - 1);
            }
            self.spots[spot] = u32::try_from(place).unwrap_or(EMPTY);
        }
    }

    fn push(&mut self, name: Atom, flags: Flags) {
        self.keys.push((name, flags));
        self.index(self.keys.len() - 1);
    }

    fn cut(&self, count: u32) -> Self {
        let mut table = Self {
            keys: self.keys[..count as usize].to_vec(),
            spots: Vec::new(),
        };
        table.index(0);
        table
    }
}

impl Shapes {
    fn add(&mut self, shape: Shape) -> ShapeRef {
        if let Some(place) = self.free.pop() {
            self.all[place as usize] = shape;
            return ShapeRef(place);
        }
        self.all.push(shape);
        ShapeRef(u32::try_from(self.all.len() - 1).unwrap_or(0))
    }

    pub fn root(&mut self, prototype: Option<ObjectRef>) -> ShapeRef {
        if let Some(shape) = self.roots.get(&prototype) {
            return *shape;
        }
        let shape = self.add(Shape {
            prototype,
            table: Rc::default(),
            count: 0,
            is_own: false,
            next: Vec::new(),
            is_kept: false,
            is_free: false,
        });
        self.roots.insert(prototype, shape);
        shape
    }

    #[must_use]
    pub fn find_root(&self, prototype: ObjectRef) -> ShapeRef {
        let known = self.roots.get(&Some(prototype));
        known.copied().unwrap_or(ShapeRef(u32::MAX))
    }

    #[must_use]
    pub fn prototype(&self, shape: ShapeRef) -> Option<ObjectRef> {
        self.all[shape.place()].prototype
    }

    #[must_use]
    pub fn find(&self, shape: ShapeRef, name: Atom) -> Option<(u32, Flags)> {
        let shape = &self.all[shape.place()];
        if shape.count == 0 {
            return None;
        }
        let table = shape.table.borrow();
        let place = table.find(name, shape.count)?;
        Some((place, table.keys[place as usize].1))
    }

    #[must_use]
    pub fn keys(&self, shape: ShapeRef) -> Vec<(Atom, Flags)> {
        let shape = &self.all[shape.place()];
        shape.table.borrow().keys[..shape.count as usize].to_vec()
    }

    #[must_use]
    pub fn is_own(&self, shape: ShapeRef) -> bool {
        self.all[shape.place()].is_own
    }

    pub fn with(&mut self, from: ShapeRef, name: Atom, flags: Flags) -> ShapeRef {
        let here = &mut self.all[from.place()];
        if here.is_own {
            here.table.borrow_mut().push(name, flags);
            here.count += 1;
            return from;
        }
        let known = here
            .next
            .iter()
            .find(|(key, known, _)| *key == name && *known == flags);
        if let Some((_, _, next)) = known {
            return *next;
        }
        if here.count >= MOST_SHARED || here.next.len() > 200 {
            let own = self.alone(from);
            return self.with(own, name, flags);
        }
        let is_last = here.table.borrow().keys.len() == here.count as usize;
        let table = if is_last {
            here.table.clone()
        } else {
            Rc::new(RefCell::new(here.table.borrow().cut(here.count)))
        };
        table.borrow_mut().push(name, flags);
        let (prototype, count) = (here.prototype, here.count + 1);
        let next = self.add(Shape {
            prototype,
            table,
            count,
            is_own: false,
            next: Vec::new(),
            is_kept: false,
            is_free: false,
        });
        self.all[from.place()].next.push((name, flags, next));
        next
    }

    #[must_use]
    pub fn with_known(&self, from: ShapeRef, name: Atom, flags: Flags) -> Option<ShapeRef> {
        let next = self.all[from.place()].next.iter();
        let mut same = next.filter(|(key, known, _)| *key == name && *known == flags);
        same.next().map(|(_, _, next)| *next)
    }

    pub fn alone(&mut self, from: ShapeRef) -> ShapeRef {
        let here = &self.all[from.place()];
        let table = here.table.borrow().cut(here.count);
        let (prototype, count) = (here.prototype, here.count);
        self.add(Shape {
            prototype,
            table: Rc::new(RefCell::new(table)),
            count,
            is_own: true,
            next: Vec::new(),
            is_kept: false,
            is_free: false,
        })
    }

    pub fn with_prototype(&mut self, from: ShapeRef, prototype: Option<ObjectRef>) -> ShapeRef {
        if self.all[from.place()].count == 0 {
            return self.root(prototype);
        }
        let shape = self.alone(from);
        self.all[shape.place()].prototype = prototype;
        shape
    }

    pub fn with_flags(&mut self, from: ShapeRef, slot: u32, flags: Flags) -> ShapeRef {
        let shape = self.alone(from);
        let here = &self.all[shape.place()];
        here.table.borrow_mut().keys[slot as usize].1 = flags;
        shape
    }

    pub fn without(&mut self, from: ShapeRef, slot: u32) -> ShapeRef {
        let shape = self.alone(from);
        let here = &mut self.all[shape.place()];
        here.count -= 1;
        let mut table = here.table.borrow_mut();
        table.keys.remove(slot as usize);
        table.spots.clear();
        table.index(0);
        drop(table);
        shape
    }

    pub fn mark(&mut self, shape: ShapeRef) {
        let here = &mut self.all[shape.place()];
        if !here.is_kept {
            here.is_kept = true;
            self.waiting.push(shape);
        }
    }

    pub fn next_waiting(&mut self) -> Option<ShapeRef> {
        self.waiting.pop()
    }

    pub fn sweep(&mut self, atoms: &Atoms) {
        self.sweeps += 1;
        self.epoch += 1;
        let kept: Vec<bool> = self.all.iter().map(|shape| shape.is_kept).collect();
        self.roots.retain(|_, shape| kept[shape.place()]);
        for (place, shape) in (0..).zip(&mut self.all) {
            if shape.is_free {
                continue;
            }
            if shape.is_kept {
                shape.is_kept = false;
                shape.next.retain(|(_, _, next)| kept[next.place()]);
                for (name, _) in &shape.table.borrow().keys {
                    atoms.keep(*name);
                }
            } else {
                shape.is_free = true;
                shape.next = Vec::new();
                shape.table = Rc::default();
                self.free.push(place);
            }
        }
    }
}
