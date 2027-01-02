use crate::geometry::Point;
use crate::num::to_f32;
use crate::path::Path;
use crate::postscript;
use alloc::vec::Vec;

const ON_CURVE: u8 = 0x01;
const SHORT_X: u8 = 0x02;
const SHORT_Y: u8 = 0x04;
const REPEAT: u8 = 0x08;
const SAME_OR_POSITIVE_X: u8 = 0x10;
const SAME_OR_POSITIVE_Y: u8 = 0x20;

const WORD_OFFSETS: u16 = 0x0001;
const OFFSETS_ARE_XY: u16 = 0x0002;
const ONE_SCALE: u16 = 0x0008;
const MORE_PARTS: u16 = 0x0020;
const TWO_SCALES: u16 = 0x0040;
const FULL_MATRIX: u16 = 0x0080;

const DEEPEST_PART: u8 = 4;

#[derive(Clone, Copy)]
pub struct Table<'a>(&'a [u8]);

impl<'a> Table<'a> {
    pub fn from(self, start: usize) -> Option<Self> {
        self.0.get(start..).map(Table)
    }

    pub fn slice(self, start: usize, length: usize) -> Option<Self> {
        self.0.get(start..start.checked_add(length)?).map(Table)
    }

    pub fn u8(self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }

    pub fn u16(self, at: usize) -> Option<u16> {
        self.0
            .get(at..)?
            .first_chunk()
            .copied()
            .map(u16::from_be_bytes)
    }

    pub fn i16(self, at: usize) -> Option<i16> {
        self.0
            .get(at..)?
            .first_chunk()
            .copied()
            .map(i16::from_be_bytes)
    }

    pub fn u32(self, at: usize) -> Option<usize> {
        let value = self
            .0
            .get(at..)?
            .first_chunk()
            .copied()
            .map(u32::from_be_bytes)?;
        usize::try_from(value).ok()
    }

    pub fn number(self) -> Option<usize> {
        (1..=4).contains(&self.0.len()).then(|| {
            let add = |total: usize, byte: &u8| total << 8 | usize::from(*byte);
            self.0.iter().fold(0, add)
        })
    }

    fn table(self, name: [u8; 4]) -> Option<Table<'a>> {
        let count = usize::from(self.u16(4)?);
        (0..count).map(|entry| 12 + entry * 16).find_map(|entry| {
            let found = self.0.get(entry..entry + 4)? == name;
            found
                .then(|| self.slice(self.u32(entry + 8)?, self.u32(entry + 12)?))
                .flatten()
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GlyphId(u16);

impl GlyphId {
    pub const fn is_missing(self) -> bool {
        self.0 == 0
    }
}

#[derive(Clone, Copy)]
enum Outlines<'a> {
    Listed {
        glyphs: Table<'a>,
        offsets: Table<'a>,
        is_wide: bool,
    },
    Written(postscript::Outlines<'a>),
}

pub struct Face<'a> {
    characters: Table<'a>,
    advances: Table<'a>,
    outlines: Outlines<'a>,
    advance_count: usize,
    units: f32,
    pub ascent: f32,
    pub descent: f32,
}

impl<'a> Face<'a> {
    pub fn parse(data: &'a [u8]) -> Option<Self> {
        let file = Table(data);
        let head = file.table(*b"head")?;
        let header = file.table(*b"hhea")?;
        let units = f32::from(head.u16(18)?).max(1.0);
        let outlines = match file.table(*b"CFF ") {
            Some(table) => Outlines::Written(postscript::Outlines::read(table)?),
            None => Outlines::Listed {
                glyphs: file.table(*b"glyf")?,
                offsets: file.table(*b"loca")?,
                is_wide: head.i16(50)? != 0,
            },
        };
        Some(Self {
            characters: character_map(file.table(*b"cmap")?)?,
            advances: file.table(*b"hmtx")?,
            outlines,
            advance_count: usize::from(header.u16(34)?),
            units,
            ascent: f32::from(header.i16(4)?) / units,
            descent: -f32::from(header.i16(6)?) / units,
        })
    }

    pub fn glyph(&self, character: char) -> GlyphId {
        GlyphId(self.find(character).unwrap_or(0))
    }

    pub fn advance(&self, glyph: GlyphId) -> f32 {
        let entry = usize::from(glyph.0).min(self.advance_count.saturating_sub(1));
        self.advances
            .u16(entry * 4)
            .map_or(0.0, |advance| f32::from(advance) / self.units)
    }

    pub fn outline(&self, glyph: GlyphId) -> Path {
        let mut path = Path::default();
        let complete = match &self.outlines {
            Outlines::Written(outlines) => outlines.draw(glyph.0, &mut path),
            Outlines::Listed { .. } => self.draw(glyph.0, DEEPEST_PART, &mut path),
        };
        if complete.is_none() {
            return Path::default();
        }
        let mut upright = Path::default();
        upright.append(&path, |point| Point {
            x: point.x / self.units,
            y: -point.y / self.units,
        });
        upright
    }

    fn find(&self, character: char) -> Option<u16> {
        let map = self.characters;
        if map.u16(0)? == 12 {
            return find_wide(map, usize::try_from(u32::from(character)).ok()?);
        }
        let code = u16::try_from(u32::from(character)).ok()?;
        let doubled = usize::from(map.u16(6)?);
        let segment = (0..doubled)
            .step_by(2)
            .find(|&at| map.u16(14 + at) >= Some(code))?;
        let start = map.u16(16 + doubled + segment)?;
        if code < start {
            return None;
        }
        let delta = map.u16(16 + doubled * 2 + segment)?;
        let range_at = 16 + doubled * 3 + segment;
        let range = usize::from(map.u16(range_at)?);
        if range == 0 {
            return Some(code.wrapping_add(delta));
        }
        match map.u16(range_at + range + usize::from(code - start) * 2)? {
            0 => None,
            glyph => Some(glyph.wrapping_add(delta)),
        }
    }

    fn location(&self, glyph: u16) -> Option<Table<'a>> {
        let Outlines::Listed {
            glyphs,
            offsets,
            is_wide,
        } = self.outlines
        else {
            return None;
        };
        let glyph = usize::from(glyph);
        let at = |entry: usize| {
            if is_wide {
                offsets.u32(entry * 4)
            } else {
                offsets.u16(entry * 2).map(|half| usize::from(half) * 2)
            }
        };
        let start = at(glyph)?;
        glyphs.slice(start, at(glyph + 1)?.checked_sub(start)?)
    }

    fn draw(&self, glyph: u16, depth: u8, path: &mut Path) -> Option<()> {
        let data = self.location(glyph)?;
        if data.0.is_empty() {
            return Some(());
        }
        match usize::try_from(data.i16(0)?) {
            Ok(contours) => draw_simple(data.from(10)?, contours, path),
            Err(_) => self.draw_parts(data.from(10)?, depth.checked_sub(1)?, path),
        }
    }

    fn draw_parts(&self, data: Table<'_>, depth: u8, path: &mut Path) -> Option<()> {
        let mut at = 0;
        loop {
            let flags = data.u16(at)?;
            let glyph = data.u16(at + 2)?;
            at += 4;
            let (x, y) = if flags & WORD_OFFSETS == 0 {
                let [x, y] = [data.u8(at)?, data.u8(at + 1)?].map(u8::cast_signed);
                at += 2;
                (f32::from(x), f32::from(y))
            } else {
                at += 4;
                (f32::from(data.i16(at - 4)?), f32::from(data.i16(at - 2)?))
            };
            if flags & OFFSETS_ARE_XY == 0 {
                return None;
            }
            let mut number = || {
                at += 2;
                data.i16(at - 2).map(|value| f32::from(value) / 16384.0)
            };
            let matrix = if flags & ONE_SCALE != 0 {
                let scale = number()?;
                [scale, 0.0, 0.0, scale]
            } else if flags & TWO_SCALES != 0 {
                [number()?, 0.0, 0.0, number()?]
            } else if flags & FULL_MATRIX != 0 {
                [number()?, number()?, number()?, number()?]
            } else {
                [1.0, 0.0, 0.0, 1.0]
            };
            let mut part = Path::default();
            self.draw(glyph, depth, &mut part)?;
            path.append(&part, |point| Point {
                x: matrix[0] * point.x + matrix[2] * point.y + x,
                y: matrix[1] * point.x + matrix[3] * point.y + y,
            });
            if flags & MORE_PARTS == 0 {
                return Some(());
            }
        }
    }
}

fn character_map(tables: Table<'_>) -> Option<Table<'_>> {
    let count = usize::from(tables.u16(2)?);
    let of_format = |format: u16| {
        (0..count).map(|entry| 4 + entry * 8).find_map(|entry| {
            let map = tables.from(tables.u32(entry + 4)?)?;
            (map.u16(0)? == format).then_some(map)
        })
    };
    of_format(12).or_else(|| of_format(4))
}

fn find_wide(map: Table<'_>, code: usize) -> Option<u16> {
    let (mut low, mut high) = (0, map.u32(12)?);
    while low < high {
        let middle = low.midpoint(high);
        let group = map.slice(middle.checked_mul(12)?.checked_add(16)?, 12)?;
        let (start, end) = (group.u32(0)?, group.u32(4)?);
        if code < start {
            high = middle;
        } else if code > end {
            low = middle + 1;
        } else {
            let glyph = u16::try_from(group.u32(8)?.checked_add(code - start)?).ok()?;
            return (glyph != 0).then_some(glyph);
        }
    }
    None
}

#[derive(Clone, Copy, Default)]
struct OutlinePoint {
    at: Point,
    on_curve: bool,
}

fn draw_simple(data: Table<'_>, contours: usize, path: &mut Path) -> Option<()> {
    let ends = (0..contours)
        .map(|contour| data.u16(contour * 2).map(usize::from))
        .collect::<Option<Vec<_>>>()?;
    let count = ends.last().map_or(0, |last| last + 1);
    let hints = usize::from(data.u16(contours * 2)?);
    let mut at = contours * 2 + 2 + hints;

    let mut flags = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = data.u8(at)?;
        at += 1;
        let mut repeats = 1;
        if flag & REPEAT != 0 {
            repeats += usize::from(data.u8(at)?);
            at += 1;
        }
        flags.extend(core::iter::repeat_n(flag, repeats));
    }
    flags.truncate(count);

    let across = coordinates(data, &mut at, &flags, SHORT_X, SAME_OR_POSITIVE_X)?;
    let down = coordinates(data, &mut at, &flags, SHORT_Y, SAME_OR_POSITIVE_Y)?;
    let points: Vec<OutlinePoint> = flags
        .iter()
        .zip(across.iter().zip(&down))
        .map(|(flag, (&x, &y))| OutlinePoint {
            at: Point { x, y },
            on_curve: flag & ON_CURVE != 0,
        })
        .collect();

    let mut start = 0;
    for end in ends {
        draw_contour(points.get(start..=end)?, path);
        start = end + 1;
    }
    Some(())
}

fn coordinates(
    data: Table<'_>,
    at: &mut usize,
    flags: &[u8],
    short: u8,
    same_or_positive: u8,
) -> Option<Vec<f32>> {
    let mut value = 0_i32;
    flags
        .iter()
        .map(|flag| {
            let marked = flag & same_or_positive != 0;
            if flag & short != 0 {
                let step = i32::from(data.u8(*at)?);
                *at += 1;
                value += if marked { step } else { -step };
            } else if !marked {
                value += i32::from(data.i16(*at)?);
                *at += 2;
            }
            Some(to_f32(value))
        })
        .collect()
}

const fn middle(first: Point, second: Point) -> Point {
    Point {
        x: f32::midpoint(first.x, second.x),
        y: f32::midpoint(first.y, second.y),
    }
}

fn draw_contour(points: &[OutlinePoint], path: &mut Path) {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return;
    };
    let start = match (first.on_curve, last.on_curve) {
        (true, _) => first.at,
        (false, true) => last.at,
        (false, false) => middle(first.at, last.at),
    };
    path.move_to(start);
    let mut control = None;
    for point in points.iter().skip(usize::from(first.on_curve)) {
        match (control, point.on_curve) {
            (None, true) => path.line_to(point.at),
            (None, false) => control = Some(point.at),
            (Some(bend), true) => {
                path.quad_to(bend, point.at);
                control = None;
            }
            (Some(bend), false) => {
                path.quad_to(bend, middle(bend, point.at));
                control = Some(point.at);
            }
        }
    }
    if let Some(bend) = control {
        path.quad_to(bend, start);
    }
}
