use crate::area::Area;
use crate::motion::OPAQUE;
use crate::shell::{Shell, Slot, Surface, View};

const WIDTHS_PER_CORNER: i32 = 48;
const FINE: i32 = 4;

struct Layer {
    slot: Slot,
    area: Area,
    opacity: u32,
    corner: i32,
}

impl<const SLOTS: usize> Shell<SLOTS> {
    pub fn compose(
        &self,
        area: Area,
        blank: u32,
        source: impl Fn(Surface, i32, i32) -> u32,
        mut paint: impl FnMut(i32, i32, u32),
    ) {
        let area = area.intersect(&self.edges().screen);
        let covered = match self.view() {
            View::App(_) if self.motion().is_none() => self.edges().window,
            _ => Area::default(),
        };
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                if !covered.contains(x, y) {
                    paint(x, y, source(Surface::Home, x, y));
                }
            }
        }
        if self.view() == View::Switcher {
            for (slot, _, card) in self.cards() {
                if self.motion().is_none_or(|motion| motion.slot != slot) {
                    self.lay(
                        &self.layer(slot, card, OPAQUE),
                        area,
                        blank,
                        &source,
                        &mut paint,
                    );
                }
            }
        }
        if let Some(motion) = self.motion() {
            let layer = self.layer(motion.slot, motion.area(), motion.opacity());
            self.lay(&layer, area, blank, &source, &mut paint);
        } else if let View::App(slot) = self.view() {
            let layer = self.layer(slot, self.edges().window, OPAQUE);
            self.lay(&layer, area, blank, &source, &mut paint);
        }
    }

    fn layer(&self, slot: Slot, area: Area, opacity: u32) -> Layer {
        let window = self.edges().window;
        let shrunk = window.width() - area.width();
        Layer {
            slot,
            area,
            opacity,
            corner: (shrunk * 2 / WIDTHS_PER_CORNER).min(area.width() / 2),
        }
    }

    fn lay(
        &self,
        layer: &Layer,
        clip: Area,
        blank: u32,
        source: &impl Fn(Surface, i32, i32) -> u32,
        paint: &mut impl FnMut(i32, i32, u32),
    ) {
        let window = self.edges().window;
        let has_picture = self.has_picture(layer.slot);
        let is_whole = layer.area == window;
        let visible = layer.area.intersect(&window).intersect(&clip);
        let read = |x: i32, y: i32| {
            let x = x.clamp(0, window.width() - 1);
            let y = y.clamp(0, window.height() - 1);
            source(Surface::App(layer.slot), x, y)
        };
        for y in visible.top..visible.bottom {
            for x in visible.left..visible.right {
                let (across, down) = (x - layer.area.left, y - layer.area.top);
                let color = if !has_picture {
                    blank
                } else if is_whole {
                    read(across, down)
                } else {
                    shrunk(&layer.area, &window, across, down, read)
                };
                let amount = layer.opacity * covered(layer, across, down) / OPAQUE;
                let color = if amount >= OPAQUE {
                    color
                } else {
                    mix(source(Surface::Home, x, y), color, amount)
                };
                paint(x, y, color);
            }
        }
    }
}

fn shrunk(
    area: &Area,
    window: &Area,
    across: i32,
    down: i32,
    read: impl Fn(i32, i32) -> u32,
) -> u32 {
    let at = |place: i32, quarter: i32, from: i32, to: i32| (place * 4 + quarter) * from / (to * 4);
    let mut sums = [0_u32; 4];
    for (right, lower) in [(1, 1), (3, 1), (1, 3), (3, 3)] {
        let x = at(across, right, window.width(), area.width());
        let y = at(down, lower, window.height(), area.height());
        for (sum, part) in sums.iter_mut().zip(read(x, y).to_be_bytes()) {
            *sum += u32::from(part);
        }
    }
    u32::from_be_bytes(sums.map(|sum| (sum / 4).to_le_bytes()[0]))
}

fn covered(layer: &Layer, across: i32, down: i32) -> u32 {
    let (corner, area) = (layer.corner, &layer.area);
    let x = across.min(area.width() - 1 - across);
    let y = down.min(area.height() - 1 - down);
    if x >= corner || y >= corner {
        return OPAQUE;
    }
    let reach = corner * 2 * FINE;
    let mut inside = 0;
    for step_y in 0..FINE {
        for step_x in 0..FINE {
            let from_x = reach - ((x * FINE + step_x) * 2 + 1);
            let from_y = reach - ((y * FINE + step_y) * 2 + 1);
            inside += u32::from(from_x * from_x + from_y * from_y <= reach * reach);
        }
    }
    inside * OPAQUE / (FINE * FINE).unsigned_abs()
}

fn mix(under: u32, over: u32, amount: u32) -> u32 {
    let mut parts = under.to_be_bytes();
    for (part, over) in parts.iter_mut().zip(over.to_be_bytes()) {
        let mixed = (u32::from(over) * amount + u32::from(*part) * (OPAQUE - amount)) / OPAQUE;
        *part = mixed.to_le_bytes()[0];
    }
    u32::from_be_bytes(parts)
}
