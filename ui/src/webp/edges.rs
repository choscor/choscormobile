use alloc::vec::Vec;

use super::lossy::Plane;

#[derive(Default)]
pub struct Filter {
    pub is_simple: bool,
    pub level: i32,
    pub sharpness: i32,
    pub whole: i32,
    pub small: i32,
    pub blocks: Vec<Edge>,
}

#[derive(Clone, Copy)]
pub struct Edge {
    limit: i32,
    inner: i32,
    sharp: i32,
    has_inside: bool,
}

const fn narrow(value: i32) -> i32 {
    if value < -128 {
        -128
    } else if value > 127 {
        127
    } else {
        value
    }
}

impl Filter {
    pub fn plan(&mut self, base: i32, is_small: bool, has_waves: bool) {
        let more = if is_small { self.small } else { 0 };
        let level = (base + self.whole + more).clamp(0, 63);
        let mut inner = level;
        if self.sharpness > 0 {
            inner >>= if self.sharpness > 4 { 2 } else { 1 };
            inner = inner.min(9 - self.sharpness);
        }
        let inner = inner.max(1);
        self.blocks.push(Edge {
            limit: if level == 0 { 0 } else { level * 2 + inner },
            inner,
            sharp: i32::from(level >= 40) + i32::from(level >= 15),
            has_inside: is_small || has_waves,
        });
    }

    pub fn run(&self, planes: &mut [Plane; 3], across: usize) {
        if self.level == 0 {
            return;
        }
        for (place, edge) in self.blocks.iter().enumerate() {
            if edge.limit == 0 {
                continue;
            }
            let (x, y) = (place % across, place / across);
            for (index, plane) in planes.iter_mut().enumerate() {
                let side = if index == 0 { 16 } else { 8 };
                if index > 0 && self.is_simple {
                    break;
                }
                let stride = plane.stride;
                let start = stride * (y * side + 1) + x * side + 1;
                for (step, along, is_inside) in [(1, stride, x > 0), (stride, 1, y > 0)] {
                    if is_inside {
                        self.line(plane, [start, step, along, side], edge, true);
                    }
                    if edge.has_inside {
                        for inside in (4..side).step_by(4) {
                            let start = start + inside * step;
                            self.line(plane, [start, step, along, side], edge, false);
                        }
                    }
                }
            }
        }
    }

    fn line(
        &self,
        plane: &mut Plane,
        [start, step, along, side]: [usize; 4],
        edge: &Edge,
        is_outer: bool,
    ) {
        let limit = (edge.limit + if is_outer { 4 } else { 0 }) * 2 + 1;
        for place in (0..side).map(|place| start + place * along) {
            let first = place - 4 * step;
            let at = |index: usize| i32::from(plane.pixels[first + index * step]);
            let near = [at(2), at(3), at(4), at(5)];
            let gap = |one: i32, two: i32| (one - two).abs();
            if gap(near[1], near[2]) * 4 + gap(near[0], near[3]) > limit {
                continue;
            }
            if self.is_simple {
                soften(&mut plane.pixels, place, step, near, true);
                continue;
            }
            let far = [at(0), at(1), at(6), at(7)];
            let steps = [
                gap(far[0], far[1]),
                gap(far[1], near[0]),
                gap(far[3], far[2]),
                gap(far[2], near[3]),
            ];
            let (left, right) = (gap(near[0], near[1]), gap(near[3], near[2]));
            let most = left.max(right);
            if most > edge.inner || steps.iter().any(|step| *step > edge.inner) {
                continue;
            }
            if most > edge.sharp {
                soften(&mut plane.pixels, place, step, near, true);
            } else if is_outer {
                let all = [far[1], near[0], near[1], near[2], near[3], far[2]];
                smooth(&mut plane.pixels, place, step, all);
            } else {
                soften(&mut plane.pixels, place, step, near, false);
            }
        }
    }
}

fn put(pixels: &mut [u8], place: usize, value: i32) {
    pixels[place] = super::lossy::clip(value);
}

fn soften(pixels: &mut [u8], place: usize, step: usize, near: [i32; 4], is_sharp: bool) {
    let [before, left, right, after] = near;
    let outer = if is_sharp { narrow(before - after) } else { 0 };
    let base = narrow(outer + 3 * (right - left));
    let low = narrow(base + 3) >> 3;
    let high = narrow(base + 4) >> 3;
    put(pixels, place - step, left + low);
    put(pixels, place, right - high);
    if !is_sharp {
        let half = (high + 1) >> 1;
        put(pixels, place - 2 * step, before + half);
        put(pixels, place + step, after - half);
    }
}

fn smooth(pixels: &mut [u8], place: usize, step: usize, all: [i32; 6]) {
    let base = narrow(narrow(all[1] - all[4]) + 3 * (all[3] - all[2]));
    for (away, share) in [(0, 27), (1, 18), (2, 9)] {
        let change = (share * base + 63) >> 7;
        put(pixels, place - (away + 1) * step, all[2 - away] + change);
        put(pixels, place + away * step, all[3 + away] - change);
    }
}
