use alloc::vec::Vec;

use crate::font::Table;
use crate::geometry::Point;
use crate::path::Path;

const MOST_ARGUMENTS: usize = 192;
const MOST_STEPS: u32 = 1 << 17;
const DEEPEST_CALL: u8 = 10;
const LONG: u16 = 12 << 8;

#[derive(Clone, Copy)]
struct Index<'a> {
    table: Table<'a>,
    count: usize,
    wide: usize,
}

#[derive(Clone, Copy)]
pub struct Outlines<'a> {
    file: Table<'a>,
    top: Table<'a>,
    shared: Index<'a>,
    glyphs: Index<'a>,
}

struct Pen<'a, 'p> {
    shared: Index<'a>,
    own: Option<Index<'a>>,
    arguments: Vec<f32>,
    at: Point,
    stems: usize,
    steps: u32,
    path: &'p mut Path,
}

impl<'a> Index<'a> {
    fn read(table: Table<'a>) -> Option<(Self, Table<'a>)> {
        let count = usize::from(table.u16(0)?);
        if count == 0 {
            let empty = Self {
                table,
                count,
                wide: 1,
            };
            return Some((empty, table.from(2)?));
        }
        let wide = usize::from(table.u8(2)?);
        let index = Self { table, count, wide };
        Some((index, table.from(index.place(count)?)?))
    }

    fn place(&self, entry: usize) -> Option<usize> {
        let offset = self.table.slice(3 + entry * self.wide, self.wide)?;
        let offset = offset.number()?;
        Some(2 + (self.count + 1) * self.wide + offset)
    }

    fn get(&self, entry: usize) -> Option<Table<'a>> {
        if entry >= self.count {
            return None;
        }
        let start = self.place(entry)?;
        let length = self.place(entry + 1)?.checked_sub(start)?;
        self.table.slice(start, length)
    }

    fn routine(&self, number: f32) -> Option<Table<'a>> {
        let bias = match self.count {
            0..1240 => 107,
            1240..33900 => 1131,
            _ => 32768,
        };
        self.get(usize::try_from(crate::num::round(number) + bias).ok()?)
    }
}

fn setting(dictionary: Table<'_>, wanted: u16) -> Option<[usize; 2]> {
    let mut found = [0; 2];
    let mut at = 0;
    loop {
        let first = dictionary.u8(at)?;
        at += 1;
        let value = match first {
            0..=21 => {
                let mut name = u16::from(first);
                if first == 12 {
                    name = LONG | u16::from(dictionary.u8(at)?);
                    at += 1;
                }
                if name == wanted {
                    return Some(found);
                }
                found = [0; 2];
                continue;
            }
            28 => i32::from(dictionary.i16(at)?),
            29 => i32::try_from(dictionary.u32(at)?).unwrap_or(-1),
            30 => {
                while dictionary.u8(at)? & 15 != 15 {
                    at += 1;
                }
                at += 1;
                -1
            }
            32..=246 => i32::from(first) - 139,
            247..=250 => (i32::from(first) - 247) * 256 + i32::from(dictionary.u8(at)?) + 108,
            251..=254 => (251 - i32::from(first)) * 256 - i32::from(dictionary.u8(at)?) - 108,
            _ => return None,
        };
        at += match first {
            28 => 2,
            29 => 4,
            247..=254 => 1,
            _ => 0,
        };
        found = [found[1], usize::try_from(value).unwrap_or(0)];
    }
}

impl<'a> Outlines<'a> {
    pub fn read(file: Table<'a>) -> Option<Self> {
        let (_, rest) = Index::read(file.from(usize::from(file.u8(2)?))?)?;
        let (tops, rest) = Index::read(rest)?;
        let (_, rest) = Index::read(rest)?;
        let (shared, _) = Index::read(rest)?;
        let top = tops.get(0)?;
        let [_, glyphs] = setting(top, 17)?;
        let (glyphs, _) = Index::read(file.from(glyphs)?)?;
        Some(Self {
            file,
            top,
            shared,
            glyphs,
        })
    }

    fn part(&self, glyph: u16) -> Option<usize> {
        let [_, select] = setting(self.top, LONG | 0x25)?;
        let select = self.file.from(select)?;
        if select.u8(0)? == 0 {
            return select.u8(1 + usize::from(glyph)).map(usize::from);
        }
        let ranges = usize::from(select.u16(1)?);
        let range = (0..ranges)
            .take_while(|range| select.u16(3 + range * 3) <= Some(glyph))
            .last()?;
        select.u8(5 + range * 3).map(usize::from)
    }

    fn own(&self, glyph: u16) -> Option<Index<'a>> {
        let holder = match setting(self.top, LONG | 0x24) {
            Some([_, parts]) => {
                let (parts, _) = Index::read(self.file.from(parts)?)?;
                parts.get(self.part(glyph)?)?
            }
            None => self.top,
        };
        let [size, place] = setting(holder, 18)?;
        let [_, routines] = setting(self.file.slice(place, size)?, 19)?;
        Some(Index::read(self.file.from(place + routines)?)?.0)
    }

    pub fn draw(&self, glyph: u16, path: &mut Path) -> Option<()> {
        let mut pen = Pen {
            shared: self.shared,
            own: self.own(glyph),
            arguments: Vec::new(),
            at: Point::default(),
            stems: 0,
            steps: 0,
            path,
        };
        pen.run(self.glyphs.get(glyph.into())?, DEEPEST_CALL)?;
        Some(())
    }
}

impl Pen<'_, '_> {
    fn run(&mut self, code: Table<'_>, depth: u8) -> Option<bool> {
        let mut at = 0;
        while let Some(first) = code.u8(at) {
            at += 1;
            self.steps += 1;
            if self.steps > MOST_STEPS || self.arguments.len() > MOST_ARGUMENTS {
                return None;
            }
            let byte = f32::from(first);
            let value = match first {
                28 => f32::from(code.i16(at)?),
                32..=246 => byte - 139.0,
                247..=250 => (byte - 247.0) * 256.0 + f32::from(code.u8(at)?) + 108.0,
                251..=254 => (251.0 - byte) * 256.0 - f32::from(code.u8(at)?) - 108.0,
                255 => f32::from(code.i16(at)?) + f32::from(code.u16(at + 2)?) / 65536.0,
                10 | 29 => {
                    let routines = if first == 10 { self.own? } else { self.shared };
                    let routine = routines.routine(self.arguments.pop()?)?;
                    if self.run(routine, depth.checked_sub(1)?)? {
                        return Some(true);
                    }
                    continue;
                }
                11 => return Some(false),
                14 => return Some(true),
                19 | 20 => {
                    self.stems += self.arguments.len() / 2;
                    self.arguments.clear();
                    at += self.stems.div_ceil(8);
                    continue;
                }
                12 => {
                    let arguments = core::mem::take(&mut self.arguments);
                    self.bend(code.u8(at)?, &arguments)?;
                    at += 1;
                    continue;
                }
                _ => {
                    let arguments = core::mem::take(&mut self.arguments);
                    self.step(first, &arguments)?;
                    continue;
                }
            };
            at += match first {
                28 => 2,
                247..=254 => 1,
                255 => 4,
                _ => 0,
            };
            self.arguments.push(value);
        }
        Some(false)
    }

    fn by(&mut self, x: f32, y: f32) -> Point {
        self.at = Point {
            x: self.at.x + x,
            y: self.at.y + y,
        };
        self.at
    }

    fn line(&mut self, x: f32, y: f32) {
        let end = self.by(x, y);
        self.path.line_to(end);
    }

    fn curve(&mut self, sides: [f32; 6]) {
        let [first, second, end] =
            [(0, 1), (2, 3), (4, 5)].map(|(x, y)| self.by(sides[x], sides[y]));
        self.path.curve_to(first, second, end);
    }

    fn curves(&mut self, all: &[f32]) {
        for sides in all.as_chunks().0 {
            self.curve(*sides);
        }
    }

    fn lines(&mut self, all: &[f32]) {
        for [x, y] in all.as_chunks().0 {
            self.line(*x, *y);
        }
    }

    fn step(&mut self, name: u8, all: &[f32]) -> Option<()> {
        match name {
            1 | 3 | 18 | 23 => self.stems += all.len() / 2,
            4 | 21 | 22 => {
                let (x, y) = match (name, all) {
                    (4, [.., y]) => (0.0, *y),
                    (22, [.., x]) => (*x, 0.0),
                    (_, [.., x, y]) => (*x, *y),
                    _ => return None,
                };
                let start = self.by(x, y);
                self.path.move_to(start);
            }
            5 => self.lines(all),
            6 | 7 => {
                for (place, side) in all.iter().enumerate() {
                    if (place % 2 == 0) == (name == 6) {
                        self.line(*side, 0.0);
                    } else {
                        self.line(0.0, *side);
                    }
                }
            }
            8 => self.curves(all),
            24 => {
                let (curves, line) = all.split_at_checked(all.len().checked_sub(2)?)?;
                self.curves(curves);
                self.lines(line);
            }
            25 => {
                let (lines, curve) = all.split_at_checked(all.len().checked_sub(6)?)?;
                self.lines(lines);
                self.curves(curve);
            }
            26 | 27 => {
                let (mut aside, mut rest) = (0.0, all);
                if all.len() % 4 == 1 {
                    (aside, rest) = (*all.first()?, all.get(1..)?);
                }
                for [start, x, y, end] in rest.as_chunks().0 {
                    self.curve(if name == 26 {
                        [aside, *start, *x, *y, 0.0, *end]
                    } else {
                        [*start, aside, *x, *y, *end, 0.0]
                    });
                    aside = 0.0;
                }
            }
            30 | 31 => {
                let (curves, last) = all.as_chunks();
                let mut is_across = name == 31;
                for (place, [start, x, y, end]) in curves.iter().enumerate() {
                    let is_last = place + 1 == curves.len();
                    let aside = last.first().filter(|_| is_last).copied().unwrap_or(0.0);
                    self.curve(if is_across {
                        [*start, 0.0, *x, *y, aside, *end]
                    } else {
                        [0.0, *start, *x, *y, *end, aside]
                    });
                    is_across = !is_across;
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn bend(&mut self, name: u8, all: &[f32]) -> Option<()> {
        match (name, all) {
            (34, &[first, x, y, second, third, fourth, last]) => {
                self.curve([first, 0.0, x, y, second, 0.0]);
                self.curve([third, 0.0, fourth, -y, last, 0.0]);
            }
            (35, [curves @ .., _]) => self.curves(curves),
            (36, &[x, y, next_x, next_y, second, third, fourth, rise, last]) => {
                self.curve([x, y, next_x, next_y, second, 0.0]);
                self.curve([third, 0.0, fourth, rise, last, -(y + next_y + rise)]);
            }
            (37, [sides @ .., last]) => {
                let (first, rest) = sides.split_first_chunk::<6>()?;
                let &[third, rise, fourth, next_rise] = rest else {
                    return None;
                };
                let sum = |from: usize| sides.iter().skip(from).step_by(2).sum::<f32>();
                let (x, y) = (sum(0), sum(1));
                let (x, y) = if x.abs() > y.abs() {
                    (*last, -y)
                } else {
                    (-x, *last)
                };
                self.curve(*first);
                self.curve([third, rise, fourth, next_rise, x, y]);
            }
            _ => return None,
        }
        Some(())
    }
}
