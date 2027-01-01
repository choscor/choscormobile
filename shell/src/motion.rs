use crate::area::Area;
use crate::shell::Slot;

const DURATION: u32 = 200;
const WHOLE: i32 = 1000;
pub const OPAQUE: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fade {
    Nothing,
    In,
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Motion {
    pub slot: Slot,
    from: Area,
    to: Area,
    fade: Fade,
    left: u32,
}

impl Motion {
    pub const fn new(slot: Slot, from: Area, to: Area, fade: Fade) -> Self {
        Self {
            slot,
            from,
            to,
            fade,
            left: DURATION,
        }
    }

    pub const fn after(mut self, milliseconds: u32) -> Option<Self> {
        self.left = self.left.saturating_sub(milliseconds);
        if self.left == 0 { None } else { Some(self) }
    }

    #[expect(clippy::cast_possible_wrap)]
    const fn share(&self) -> i32 {
        let left = (self.left * WHOLE as u32 / DURATION) as i32;
        WHOLE - left * left / WHOLE
    }

    pub const fn area(&self) -> Area {
        self.from.between(&self.to, self.share(), WHOLE)
    }

    pub const fn opacity(&self) -> u32 {
        let share = self.share().unsigned_abs() * OPAQUE / WHOLE.unsigned_abs();
        match self.fade {
            Fade::Nothing => OPAQUE,
            Fade::In => share,
            Fade::Out => OPAQUE - share,
        }
    }
}
