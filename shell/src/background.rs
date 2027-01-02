use crate::{Shell, Slot, Surface};

pub const TIME_TO_FINISH: u32 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Free,
    Finishing { left: u32 },
    Frozen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Freeze(Slot),
    Thaw(Slot),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Background<const SLOTS: usize>([Place; SLOTS]);

impl<const SLOTS: usize> Background<SLOTS> {
    pub const EMPTY: Self = Self([Place::Free; SLOTS]);

    pub fn advance(&mut self, shell: &Shell<SLOTS>, milliseconds: u32, mut turn: impl FnMut(Turn)) {
        for (slot, place) in (0..).map(Slot).zip(&mut self.0) {
            let is_behind = shell.app_in(slot).is_some() && shell.in_front() != Surface::App(slot);
            let after = match *place {
                _ if !is_behind => Place::Free,
                Place::Free => Place::Finishing {
                    left: TIME_TO_FINISH,
                },
                Place::Finishing { left } if left > milliseconds => Place::Finishing {
                    left: left - milliseconds,
                },
                Place::Finishing { .. } | Place::Frozen => Place::Frozen,
            };
            match (*place == Place::Frozen, after == Place::Frozen) {
                (false, true) => turn(Turn::Freeze(slot)),
                (true, false) => turn(Turn::Thaw(slot)),
                _ => {}
            }
            *place = after;
        }
    }

    #[must_use]
    pub fn has_news(&mut self, slot: Slot) -> bool {
        let Some(place) = self.0.get_mut(usize::from(slot.0)) else {
            return false;
        };
        let was_frozen = *place == Place::Frozen;
        if *place != Place::Free {
            *place = Place::Finishing {
                left: TIME_TO_FINISH,
            };
        }
        was_frozen
    }

    pub fn is_frozen(&self, slot: Slot) -> bool {
        self.0.get(usize::from(slot.0)) == Some(&Place::Frozen)
    }

    pub fn next_change(&self) -> Option<u32> {
        let left = |place: &Place| match place {
            Place::Finishing { left } => Some(*left),
            Place::Free | Place::Frozen => None,
        };
        self.0.iter().filter_map(left).min()
    }
}
