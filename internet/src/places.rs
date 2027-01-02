use alloc::vec::Vec;

const INDEX_BITS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(pub u32);

pub(crate) struct Owned<Value> {
    pub(crate) owner: Option<u64>,
    generation: u32,
    pub(crate) value: Value,
}

pub(crate) struct Places<Value> {
    pub(crate) all: Vec<Option<Owned<Value>>>,
    most: usize,
    generation: u32,
}

impl<Value> Places<Value> {
    pub(crate) const fn new(most: usize) -> Self {
        Self {
            all: Vec::new(),
            most,
            generation: 0,
        }
    }

    pub(crate) fn count(&self, owner: u64) -> usize {
        let is_its = |place: &&Owned<Value>| place.owner == Some(owner);
        self.all.iter().flatten().filter(is_its).count()
    }

    pub(crate) fn put(&mut self, owner: u64, value: Value) -> Option<Ticket> {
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

    pub(crate) fn find(&mut self, owner: u64, ticket: Ticket) -> Option<&mut Option<Owned<Value>>> {
        let index = usize::try_from(ticket.0 % (1 << INDEX_BITS)).ok()?;
        let place = self.all.get_mut(index)?;
        let found = place.as_ref()?;
        let is_its = found.owner == Some(owner) && found.generation == ticket.0 >> INDEX_BITS;
        is_its.then_some(place)
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &Value> {
        self.all.iter().flatten().map(|place| &place.value)
    }

    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        self.all.iter_mut().flatten().map(|place| &mut place.value)
    }
}
