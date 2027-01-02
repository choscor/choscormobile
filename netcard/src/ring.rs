use crate::layout::{BUFFERS, DESCRIPTORS_PER_BUFFER, QUEUE_ENTRIES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Returned {
    pub first_descriptor: u32,
    pub written: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub place: u16,
    pub first_descriptor: u16,
    pub offered: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub buffer: u16,
    pub written: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardLied;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Ring {
    with_card: u8,
    offered: u16,
    returned: u16,
}

const _: () = assert!(BUFFERS as u32 == u8::BITS);

impl Ring {
    #[must_use]
    pub const fn is_with_card(&self, buffer: u16) -> bool {
        buffer < BUFFERS && self.with_card & 1 << buffer != 0
    }

    #[must_use]
    pub fn free(&self) -> Option<u16> {
        (0..BUFFERS).find(|buffer| !self.is_with_card(*buffer))
    }

    #[must_use]
    pub const fn count_with_card(&self) -> u32 {
        self.with_card.count_ones()
    }

    #[must_use]
    pub const fn has_news(&self, returned_by_card: u16) -> bool {
        returned_by_card != self.returned
    }

    pub const fn offer(&mut self, buffer: u16) -> Option<Offer> {
        if buffer >= BUFFERS || self.is_with_card(buffer) {
            return None;
        }
        self.with_card |= 1 << buffer;
        let place = self.offered % QUEUE_ENTRIES;
        self.offered = self.offered.wrapping_add(1);
        Some(Offer {
            place,
            first_descriptor: buffer * DESCRIPTORS_PER_BUFFER,
            offered: self.offered,
        })
    }

    pub fn take_back(
        &mut self,
        returned_by_card: u16,
        read: impl FnOnce(u16) -> Returned,
    ) -> Result<Option<Finished>, CardLied> {
        let waiting = returned_by_card.wrapping_sub(self.returned);
        if waiting == 0 {
            return Ok(None);
        }
        if u32::from(waiting) > self.count_with_card() {
            return Err(CardLied);
        }
        let Returned {
            first_descriptor,
            written,
        } = read(self.returned % QUEUE_ENTRIES);
        let first = u16::try_from(first_descriptor).map_err(|_| CardLied)?;
        let buffer = first / DESCRIPTORS_PER_BUFFER;
        if first % DESCRIPTORS_PER_BUFFER != 0 || !self.is_with_card(buffer) {
            return Err(CardLied);
        }
        self.with_card &= !(1 << buffer);
        self.returned = self.returned.wrapping_add(1);
        Ok(Some(Finished { buffer, written }))
    }
}
