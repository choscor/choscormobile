use alloc::vec;
use alloc::vec::Vec;

use choscormobile_unpack::{brotli, zlib};

const MOST_BYTES: usize = 16 << 20;
const MOST_TABLES: usize = 64;
const MOST_POINTS: usize = 1 << 16;
const TAGS: &[u8] = b"cmapheadhheahmtxmaxpnameOS/2postcvt fpgmglyflocaprepCFF VORGEBDTEBLCgasphdmxkernLTSHPCLTVDMXvheavmtxBASEGDEFGPOSGSUBEBSCJSTFMATHCBDTCBLCCOLRCPALSVG sbixacntavarbdatblocbslncvarfdscfeatfmtxfvargvarhstyjustlcarmortmorxopbdproptrakZapfSilfGlatGlocFeatSill";

type Tag = [u8; 4];

#[derive(Clone, Copy, Default)]
struct Input<'f>(&'f [u8]);

struct Table {
    tag: Tag,
    data: Vec<u8>,
}

struct Glyphs {
    data: Vec<u8>,
    places: Vec<u32>,
    lefts: Vec<i16>,
}

impl<'f> Input<'f> {
    fn bytes(&mut self, count: usize) -> Option<&'f [u8]> {
        let (found, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(found)
    }

    fn part(&mut self, count: usize) -> Option<Self> {
        self.bytes(count).map(Self)
    }

    fn array<const COUNT: usize>(&mut self) -> Option<[u8; COUNT]> {
        self.bytes(COUNT)?.try_into().ok()
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.array::<1>()?[0])
    }

    fn short(&mut self) -> Option<u16> {
        self.array().map(u16::from_be_bytes)
    }

    fn long(&mut self) -> Option<usize> {
        usize::try_from(u32::from_be_bytes(self.array()?)).ok()
    }

    fn packed_long(&mut self) -> Option<usize> {
        let mut value = 0_u32;
        for index in 0..5 {
            let byte = self.byte()?;
            if index == 0 && byte == 0x80 || value >> 25 != 0 {
                return None;
            }
            value = value << 7 | u32::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                return usize::try_from(value).ok();
            }
        }
        None
    }

    fn packed_short(&mut self) -> Option<u16> {
        Some(match self.byte()? {
            253 => self.short()?,
            254 => u16::from(self.byte()?) + 506,
            255 => u16::from(self.byte()?) + 253,
            byte => byte.into(),
        })
    }
}

fn put(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn whole(flavor: Tag, tables: &[Table]) -> Option<Vec<u8>> {
    let count = u16::try_from(tables.len()).ok()?;
    let mut out = Vec::from(flavor);
    for value in [count, 0, 0, 0] {
        put(&mut out, value);
    }
    let mut place = 12 + tables.len() * 16;
    for table in tables {
        out.extend_from_slice(&table.tag);
        out.extend_from_slice(&[0; 4]);
        for value in [place, table.data.len()] {
            out.extend_from_slice(&u32::try_from(value).ok()?.to_be_bytes());
        }
        place += table.data.len().next_multiple_of(4);
    }
    for table in tables {
        out.extend_from_slice(&table.data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

#[must_use]
pub fn open(file: &[u8]) -> Option<Vec<u8>> {
    if file.starts_with(b"wOFF") {
        first(file)
    } else if file.starts_with(b"wOF2") {
        second(file)
    } else {
        Some(file.to_vec())
    }
}

fn first(file: &[u8]) -> Option<Vec<u8>> {
    let mut input = Input(file.get(4..)?);
    let flavor = input.array()?;
    input.long()?;
    let count = usize::from(input.short()?);
    input.bytes(30)?;
    let (mut tables, mut total) = (Vec::new(), 0);
    for _ in 0..count.min(MOST_TABLES) {
        let tag = input.array()?;
        let (place, packed, size) = (input.long()?, input.long()?, input.long()?);
        input.long()?;
        total += size;
        if total > MOST_BYTES {
            return None;
        }
        let bytes = file.get(place..place.checked_add(packed)?)?;
        let data = if packed == size {
            bytes.to_vec()
        } else {
            zlib(bytes, size)?
        };
        tables.push(Table { tag, data });
    }
    whole(flavor, &tables)
}

fn second(file: &[u8]) -> Option<Vec<u8>> {
    let mut input = Input(file.get(4..)?);
    let flavor: Tag = input.array()?;
    input.long()?;
    let count = usize::from(input.short()?);
    input.bytes(6)?;
    let packed = input.long()?;
    input.bytes(24)?;
    if count > MOST_TABLES || flavor == *b"ttcf" {
        return None;
    }
    let mut listed = Vec::new();
    let mut total = 0_usize;
    for _ in 0..count {
        let flags = input.byte()?;
        let tag: Tag = match usize::from(flags & 63) {
            63 => input.array()?,
            known => TAGS.get(known * 4..known * 4 + 4)?.try_into().ok()?,
        };
        let mut size = input.packed_long()?;
        let is_outline = matches!(&tag, b"glyf" | b"loca");
        let is_changed = (flags >> 6 == 0) == is_outline;
        if is_changed {
            size = input.packed_long()?;
        }
        total = total.checked_add(size)?;
        listed.push((tag, size, is_changed));
    }
    if total > MOST_BYTES {
        return None;
    }
    let data = brotli(input.bytes(packed)?, total)?;
    let mut data = Input(&data);
    let mut parts = Vec::new();
    for (tag, size, is_changed) in listed {
        parts.push((tag, data.part(size)?, is_changed));
    }
    rebuilt(flavor, &parts)
}

fn rebuilt(flavor: Tag, parts: &[(Tag, Input<'_>, bool)]) -> Option<Vec<u8>> {
    let glyphs = parts
        .iter()
        .find(|(tag, _, is_changed)| tag == b"glyf" && *is_changed);
    let glyphs = match glyphs {
        Some((_, data, _)) => Some(outlines(*data)?),
        None => None,
    };
    let mut tables = Vec::new();
    for (tag, input, is_changed) in parts {
        let mut data = input.0.to_vec();
        match (tag, &glyphs) {
            (b"glyf", Some(glyphs)) => data.clone_from(&glyphs.data),
            (b"loca", Some(glyphs)) => {
                data = glyphs
                    .places
                    .iter()
                    .flat_map(|place| place.to_be_bytes())
                    .collect();
            }
            (b"head", Some(_)) => data.get_mut(50..52)?.copy_from_slice(&[0, 1]),
            (b"hmtx", Some(glyphs)) if *is_changed => {
                let (_, head, _) = parts.iter().find(|(tag, ..)| tag == b"hhea")?;
                let wide = Input(head.0.get(34..)?).short()?;
                data = advances(*input, wide.into(), &glyphs.lefts)?;
            }
            _ if *is_changed => return None,
            _ => {}
        }
        tables.push(Table { tag: *tag, data });
    }
    whole(flavor, &tables)
}

fn advances(mut input: Input<'_>, wide: usize, lefts: &[i16]) -> Option<Vec<u8>> {
    let flags = input.byte()?;
    let mut widths = input.part(wide * 2)?;
    let (near, far) = lefts.split_at_checked(wide)?;
    let mut out = Vec::new();
    for left in near {
        put(&mut out, widths.short()?);
        let left = if flags & 1 == 0 {
            input.short()?
        } else {
            left.cast_unsigned()
        };
        put(&mut out, left);
    }
    for left in far {
        let left = if flags & 2 == 0 {
            input.short()?
        } else {
            left.cast_unsigned()
        };
        put(&mut out, left);
    }
    Some(out)
}

struct Streams<'f> {
    points: Input<'f>,
    flags: Input<'f>,
    glyphs: Input<'f>,
    parts: Input<'f>,
    boxes: Input<'f>,
    programs: Input<'f>,
}

fn outlines(mut input: Input<'_>) -> Option<Glyphs> {
    input.bytes(4)?;
    let count = usize::from(input.short()?);
    input.short()?;
    let mut lengths = [0; 7];
    for length in &mut lengths {
        *length = input.long()?;
    }
    let mut contours = input.part(lengths[0])?;
    let mut streams = Streams {
        points: input.part(lengths[1])?,
        flags: input.part(lengths[2])?,
        glyphs: input.part(lengths[3])?,
        parts: input.part(lengths[4])?,
        boxes: input.part(lengths[5])?,
        programs: input.part(lengths[6])?,
    };
    let stated = streams.boxes.bytes(count.div_ceil(32) * 4)?;
    let mut found = Glyphs {
        data: Vec::new(),
        places: vec![0],
        lefts: Vec::new(),
    };
    for glyph in 0..count {
        let has_box = stated.get(glyph / 8)? >> (7 - glyph % 8) & 1 == 1;
        let sides: Option<[u8; 8]> = if has_box {
            Some(streams.boxes.array()?)
        } else {
            None
        };
        let start = found.data.len();
        match contours.short()? {
            0 => {}
            u16::MAX => streams.group(sides?, &mut found.data)?,
            contours => streams.simple(contours, sides, &mut found.data)?,
        }
        let left = found.data.get(start + 2..start + 4);
        let left = left.and_then(|left| left.try_into().ok());
        found.lefts.push(left.map_or(0, i16::from_be_bytes));
        found.data.resize(found.data.len().next_multiple_of(4), 0);
        if found.data.len() > MOST_BYTES {
            return None;
        }
        found.places.push(u32::try_from(found.data.len()).ok()?);
    }
    Some(found)
}

fn step(flag: u8, input: &mut Input<'_>) -> Option<(i32, i32)> {
    let flag = i32::from(flag & 0x7F);
    let signed = |flag: i32, value: i32| if flag & 1 == 1 { value } else { -value };
    let mut next = || input.byte().map(i32::from);
    Some(match flag {
        0..=9 => (0, signed(flag, ((flag & 0x0E) << 7) + next()?)),
        10..=19 => (signed(flag, (((flag - 10) & 0x0E) << 7) + next()?), 0),
        20..=83 => {
            let (high, low) = (flag - 20, next()?);
            (
                signed(flag, 1 + (high & 0x30) + (low >> 4)),
                signed(flag >> 1, 1 + ((high & 0x0C) << 2) + (low & 15)),
            )
        }
        84..=119 => {
            let high = flag - 84;
            (
                signed(flag, 1 + ((high / 12) << 8) + next()?),
                signed(flag >> 1, 1 + (((high % 12) >> 2) << 8) + next()?),
            )
        }
        120..=123 => {
            let (first, middle, last) = (next()?, next()?, next()?);
            (
                signed(flag, (first << 4) + (middle >> 4)),
                signed(flag >> 1, ((middle & 15) << 8) + last),
            )
        }
        _ => (
            signed(flag, (next()? << 8) + next()?),
            signed(flag >> 1, (next()? << 8) + next()?),
        ),
    })
}

impl Streams<'_> {
    fn program(&mut self, out: &mut Vec<u8>) -> Option<()> {
        let size = self.glyphs.packed_short()?;
        put(out, size);
        out.extend_from_slice(self.programs.bytes(size.into())?);
        Some(())
    }

    fn group(&mut self, sides: [u8; 8], out: &mut Vec<u8>) -> Option<()> {
        put(out, u16::MAX);
        out.extend_from_slice(&sides);
        let mut has_program = false;
        loop {
            let flags = self.parts.short()?;
            put(out, flags);
            let more = if flags & 1 == 0 { 2 } else { 4 };
            let scale = match flags {
                _ if flags & 8 != 0 => 2,
                _ if flags & 0x40 != 0 => 4,
                _ if flags & 0x80 != 0 => 8,
                _ => 0,
            };
            out.extend_from_slice(self.parts.bytes(2 + more + scale)?);
            has_program |= flags & 0x100 != 0;
            if flags & 0x20 == 0 {
                break;
            }
        }
        if has_program {
            self.program(out)?;
        }
        Some(())
    }

    fn simple(&mut self, contours: u16, sides: Option<[u8; 8]>, out: &mut Vec<u8>) -> Option<()> {
        let mut ends = Vec::new();
        let mut count = 0_usize;
        for _ in 0..contours {
            count += usize::from(self.points.packed_short()?);
            if count > MOST_POINTS {
                return None;
            }
            ends.push(u16::try_from(count.checked_sub(1)?).ok()?);
        }
        let (mut flags, mut across, mut down) = (Vec::new(), Vec::new(), Vec::new());
        let (mut x, mut y) = (0_i32, 0_i32);
        let mut reach = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for flag in self.flags.bytes(count)? {
            let (by_x, by_y) = step(*flag, &mut self.glyphs)?;
            (x, y) = (x.wrapping_add(by_x), y.wrapping_add(by_y));
            reach = [
                reach[0].min(x),
                reach[1].min(y),
                reach[2].max(x),
                reach[3].max(y),
            ];
            flags.push(u8::from(flag >> 7 == 0));
            put(&mut across, i16::try_from(by_x).ok()?.cast_unsigned());
            put(&mut down, i16::try_from(by_y).ok()?.cast_unsigned());
        }
        put(out, contours);
        match sides {
            Some(sides) => out.extend_from_slice(&sides),
            None => {
                for side in reach {
                    put(out, i16::try_from(side).ok()?.cast_unsigned());
                }
            }
        }
        for end in ends {
            put(out, end);
        }
        self.program(out)?;
        for part in [&flags, &across, &down] {
            out.extend_from_slice(part);
        }
        Some(())
    }
}
