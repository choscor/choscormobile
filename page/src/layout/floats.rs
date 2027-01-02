use alloc::vec::Vec;

use crate::css::kinds::Clear;

#[derive(Clone, Copy, Debug)]
struct Area {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    is_left: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Floats {
    areas: Vec<Area>,
    highest: f32,
}

impl Floats {
    pub const fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }

    pub fn band(&self, top: f32, height: f32, left: f32, right: f32) -> (f32, f32) {
        let bottom = top + height.max(0.01);
        let near = self
            .areas
            .iter()
            .filter(|area| area.top < bottom && area.bottom > top + 0.005);
        near.fold((left, right), |(left, right), area| {
            if area.is_left {
                (left.max(area.right), right)
            } else {
                (left, right.min(area.left))
            }
        })
    }

    pub fn next_edge(&self, top: f32) -> Option<f32> {
        self.areas
            .iter()
            .map(|area| area.bottom)
            .filter(|bottom| *bottom > top + 0.005)
            .min_by(f32::total_cmp)
    }

    pub fn fit(&self, top: f32, size: (f32, f32), left: f32, right: f32) -> (f32, f32, f32) {
        let mut top = top;
        loop {
            let (from, to) = self.band(top, size.1, left, right);
            if to - from >= size.0 - 0.01 || from <= left && to >= right {
                return (top, from, to);
            }
            match self.next_edge(top) {
                Some(next) => top = next,
                None => return (top, left, right),
            }
        }
    }

    pub fn add(
        &mut self,
        top: f32,
        size: (f32, f32),
        left: f32,
        right: f32,
        is_left: bool,
    ) -> (f32, f32) {
        let (top, from, to) = self.fit(top.max(self.highest), size, left, right);
        let x = if is_left { from } else { to - size.0 };
        self.highest = top;
        if size.1 > 0.0 {
            self.areas.push(Area {
                left: x,
                right: x + size.0,
                top,
                bottom: top + size.1,
                is_left,
            });
        }
        (x, top)
    }

    pub fn clear(&self, clear: Clear) -> Option<f32> {
        self.areas
            .iter()
            .filter(|area| match clear {
                Clear::None => false,
                Clear::Left => area.is_left,
                Clear::Right => !area.is_left,
                Clear::Both => true,
            })
            .map(|area| area.bottom)
            .max_by(f32::total_cmp)
    }
}
