use alloc::rc::Rc;
use alloc::vec::Vec;
use core::fmt;

use crate::canvas::{Canvas, mix};
use crate::color::Rgba;
use crate::geometry::{Point, Size};
use crate::inflate::inflate;
use crate::jpeg;
use crate::num::{floor, round, to_f32};

const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
const LARGEST_SIDE: u32 = 8192;
const MOST_PIXELS: usize = 1 << 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureError {
    Unknown,
    TooLarge,
    Unusual,
    Damaged,
}

#[derive(Clone, Copy, Debug)]
pub struct PictureLimits {
    pub work: usize,
    pub pixels: usize,
    pub side: usize,
}

impl PictureLimits {
    pub const NONE: Self = Self {
        work: usize::MAX,
        pixels: usize::MAX,
        side: usize::MAX,
    };

    pub(crate) fn shrink(&self, width: usize, height: usize) -> usize {
        let mut shrink = 1;
        while shrink < 8 && self.wants_smaller(width / shrink, height / shrink) {
            shrink *= 2;
        }
        shrink
    }

    fn wants_smaller(&self, width: usize, height: usize) -> bool {
        width.min(height) > 1
            && (width * height > self.pixels || width.max(height) / 2 >= self.side)
    }
}

struct Level {
    width: i32,
    height: i32,
    pixels: Vec<[u8; 4]>,
}

#[derive(Clone)]
pub struct Picture(Rc<[Level]>);

#[derive(Clone, Debug, PartialEq)]
pub struct Sampler {
    picture: Picture,
    level: usize,
    origin: Point,
    across: Point,
    down: Point,
}

struct Header {
    width: usize,
    height: usize,
    depth: u8,
    kind: u8,
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Picture({:?})", self.size())
    }
}

impl core::error::Error for PictureError {}

impl fmt::Display for PictureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unknown => "the picture is not a PNG or JPEG file",
            Self::TooLarge => "the picture is larger than 16 million pixels",
            Self::Unusual => "this kind of PNG or JPEG is not supported",
            Self::Damaged => "the picture is damaged",
        })
    }
}

impl Picture {
    pub fn decode(file: &[u8]) -> Result<Self, PictureError> {
        Self::decode_within(file, &PictureLimits::NONE)
    }

    pub fn decode_within(file: &[u8], limits: &PictureLimits) -> Result<Self, PictureError> {
        if file.starts_with(&jpeg::SIGNATURE) {
            let photo = jpeg::decode(file, limits)?;
            return Self::whole(photo.width, photo.height, photo.pixels, limits);
        }
        let mut rest = file.strip_prefix(&SIGNATURE).ok_or(PictureError::Unknown)?;
        let mut header = None;
        let (mut palette, mut clear, mut packed) = (&[][..], &[][..], Vec::new());
        while let Some((name, body, next)) = chunk(rest) {
            match name {
                b"IHDR" => header = Some(Header::read(body)?),
                b"PLTE" => palette = body,
                b"tRNS" => clear = body,
                b"IDAT" => packed.extend_from_slice(body),
                b"IEND" => break,
                _ => {}
            }
            rest = next;
        }
        let header = header.ok_or(PictureError::Damaged)?;
        if header.stride().saturating_add(1) * header.height > limits.work {
            return Err(PictureError::TooLarge);
        }
        let shrink = limits.shrink(header.width, header.height);
        let pixels = header
            .pixels(&packed, palette, clear, shrink)
            .ok_or(PictureError::Damaged)?;
        Self::whole(
            header.width / shrink,
            header.height / shrink,
            pixels,
            limits,
        )
    }

    fn whole(
        width: usize,
        height: usize,
        pixels: Vec<[u8; 4]>,
        limits: &PictureLimits,
    ) -> Result<Self, PictureError> {
        let side = |length: usize| i32::try_from(length).map_err(|_| PictureError::TooLarge);
        let mut level = Level {
            width: side(width)?,
            height: side(height)?,
            pixels,
        };
        let (mut width, mut height) = (width, height);
        while limits.wants_smaller(width, height)
            && let Some(smaller) = level.half()
        {
            level = smaller;
            (width, height) = (width / 2, height / 2);
        }
        Ok(Self::of(level))
    }

    #[must_use]
    pub fn drawn(canvas: &Canvas) -> Self {
        let bounds = canvas.bounds();
        let pixels = canvas.pixels().iter().map(|pixel| {
            let [alpha, red, green, blue] = pixel.to_be_bytes();
            [red, green, blue, alpha]
        });
        Self::of(Level {
            width: bounds.width(),
            height: bounds.height(),
            pixels: pixels.collect(),
        })
    }

    fn of(first: Level) -> Self {
        let mut levels = Vec::new();
        levels.push(first);
        while let Some(smaller) = levels.last().and_then(Level::half) {
            levels.push(smaller);
        }
        Self(levels.into())
    }

    #[must_use]
    pub fn bytes(&self) -> usize {
        self.0.iter().map(|level| level.pixels.len() * 4).sum()
    }

    #[must_use]
    pub fn size(&self) -> Size {
        self.0.first().map_or_else(Size::default, |level| Size {
            width: to_f32(level.width),
            height: to_f32(level.height),
        })
    }

    pub fn sampler(self, origin: Point, across: Point, down: Point) -> Sampler {
        let length = across.x * across.x + across.y * across.y;
        let fits = |level: &Level| to_f32(level.width) * to_f32(level.width) >= length * 0.99;
        let level = self.0.iter().rposition(fits).unwrap_or(0);
        Sampler {
            picture: self,
            level,
            origin,
            across,
            down,
        }
    }
}

fn chunk(bytes: &[u8]) -> Option<(&[u8; 4], &[u8], &[u8])> {
    let (length, rest) = bytes.split_first_chunk()?;
    let (name, rest) = rest.split_first_chunk()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
    let (body, rest) = rest.split_at_checked(length)?;
    Some((name, body, rest.get(4..)?))
}

impl Header {
    fn read(body: &[u8]) -> Result<Self, PictureError> {
        let parts = body
            .split_first_chunk::<4>()
            .and_then(|(width, rest)| Some((width, rest.split_first_chunk::<4>()?)));
        let Some((width, (height, &[depth, kind, 0, 0, interlace]))) = parts else {
            return Err(PictureError::Damaged);
        };
        let (width, height) = (u32::from_be_bytes(*width), u32::from_be_bytes(*height));
        let sound = match kind {
            0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
            3 => matches!(depth, 1 | 2 | 4 | 8),
            2 | 4 | 6 => matches!(depth, 8 | 16),
            _ => false,
        };
        if !sound || width == 0 || height == 0 {
            return Err(PictureError::Damaged);
        }
        if interlace != 0 {
            return Err(PictureError::Unusual);
        }
        let side = |length: u32| {
            usize::try_from(length)
                .ok()
                .filter(|_| length <= LARGEST_SIDE)
                .ok_or(PictureError::TooLarge)
        };
        let (width, height) = (side(width)?, side(height)?);
        if width * height > MOST_PIXELS {
            return Err(PictureError::TooLarge);
        }
        Ok(Self {
            width,
            height,
            depth,
            kind,
        })
    }

    const fn channels(&self) -> usize {
        match self.kind {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        }
    }

    fn stride(&self) -> usize {
        (self.width * self.channels() * usize::from(self.depth)).div_ceil(8)
    }

    fn pixels(
        &self,
        packed: &[u8],
        palette: &[u8],
        clear: &[u8],
        shrink: usize,
    ) -> Option<Vec<[u8; 4]>> {
        let bits = self.channels() * usize::from(self.depth);
        let stride = self.stride();
        let step = bits.div_ceil(8);
        let mut rows = inflate(packed, (stride + 1) * self.height)?;
        let mut pixels = Vec::with_capacity(self.width / shrink * (self.height / shrink));
        let mut strip = Vec::with_capacity(self.width * shrink);
        let mut above = alloc::vec![0; stride];
        for row in rows.chunks_mut(stride + 1) {
            let (filter, row) = row.split_first_mut()?;
            unfilter(*filter, row, &above, step)?;
            for column in 0..self.width {
                strip.push(self.pixel(row, column, palette, clear)?);
            }
            if strip.len() >= self.width * shrink {
                let mut level = Level {
                    width: i32::try_from(self.width).ok()?,
                    height: i32::try_from(shrink).ok()?,
                    pixels: core::mem::take(&mut strip),
                };
                while level.height > 1 {
                    level = level.half()?;
                }
                pixels.append(&mut level.pixels);
            }
            above.copy_from_slice(row);
        }
        Some(pixels)
    }

    fn sample(&self, row: &[u8], place: usize) -> Option<u8> {
        let depth = usize::from(self.depth);
        match depth {
            16 => row.get(place * 2).copied(),
            8 => row.get(place).copied(),
            _ => {
                let bit = place * depth;
                let byte = *row.get(bit / 8)?;
                Some(byte >> (8 - depth - bit % 8) & ((1 << depth) - 1))
            }
        }
    }

    fn pixel(&self, row: &[u8], column: usize, palette: &[u8], clear: &[u8]) -> Option<[u8; 4]> {
        let start = column * self.channels();
        let at = |channel: usize| self.sample(row, start + channel);
        let hidden = |channels: usize| {
            self.depth <= 8
                && clear.len() == channels * 2
                && (0..channels).all(|channel| at(channel) == clear.get(channel * 2 + 1).copied())
        };
        let shown = |is_hidden: bool| if is_hidden { 0 } else { u8::MAX };
        Some(match self.kind {
            0 => {
                let most = if self.depth >= 8 {
                    u8::MAX
                } else {
                    (1 << self.depth) - 1
                };
                let gray = at(0)? * (u8::MAX / most);
                [gray, gray, gray, shown(hidden(1))]
            }
            2 => [at(0)?, at(1)?, at(2)?, shown(hidden(3))],
            3 => {
                let index = usize::from(at(0)?);
                let color = palette.get(index * 3..index * 3 + 3)?;
                let alpha = clear.get(index).copied().unwrap_or(u8::MAX);
                [*color.first()?, *color.get(1)?, *color.get(2)?, alpha]
            }
            4 => {
                let gray = at(0)?;
                [gray, gray, gray, at(1)?]
            }
            _ => [at(0)?, at(1)?, at(2)?, at(3)?],
        })
    }
}

fn unfilter(filter: u8, row: &mut [u8], above: &[u8], step: usize) -> Option<()> {
    for place in 0..row.len() {
        let before = place.checked_sub(step);
        let left = before
            .and_then(|place| row.get(place))
            .map_or(0, |&byte| u16::from(byte));
        let corner = before
            .and_then(|place| above.get(place))
            .map_or(0, |&byte| u16::from(byte));
        let up = u16::from(*above.get(place)?);
        let guess = match filter {
            0 => 0,
            1 => left,
            2 => up,
            3 => left.midpoint(up),
            4 => {
                let (to_left, to_up) = (up.abs_diff(corner), left.abs_diff(corner));
                let to_corner = (left + up).abs_diff(corner * 2);
                if to_left <= to_up && to_left <= to_corner {
                    left
                } else if to_up <= to_corner {
                    up
                } else {
                    corner
                }
            }
            _ => return None,
        };
        let byte = row.get_mut(place)?;
        *byte = byte.wrapping_add(u8::try_from(guess).ok()?);
    }
    Some(())
}

impl Level {
    fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let (x, y) = (x.clamp(0, self.width - 1), y.clamp(0, self.height - 1));
        let place = usize::try_from(y * self.width + x);
        place
            .ok()
            .and_then(|place| self.pixels.get(place))
            .copied()
            .unwrap_or_default()
    }

    fn half(&self) -> Option<Self> {
        if self.width < 2 || self.height < 2 {
            return None;
        }
        let (width, height) = (self.width / 2, self.height / 2);
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .map(|(right, lower)| self.at(x * 2 + right, y * 2 + lower));
                pixels.push(average(four));
            }
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }
}

fn average(four: [[u8; 4]; 4]) -> [u8; 4] {
    let alpha: u32 = four.iter().map(|[.., alpha]| u32::from(*alpha)).sum();
    let channel = |pick: fn(&[u8; 4]) -> u8| {
        let total: u32 = four
            .iter()
            .map(|pixel| u32::from(pick(pixel)) * u32::from(pixel[3]))
            .sum();
        u8::try_from((total + alpha / 2).checked_div(alpha).unwrap_or(0)).unwrap_or(u8::MAX)
    };
    [
        channel(|pixel| pixel[0]),
        channel(|pixel| pixel[1]),
        channel(|pixel| pixel[2]),
        u8::try_from((alpha + 2) / 4).unwrap_or(u8::MAX),
    ]
}

fn mix_pixels(from: [u8; 4], to: [u8; 4], amount: f32) -> [u8; 4] {
    let amount = u8::try_from(round(amount * 255.0)).unwrap_or(u8::MAX);
    let [red, green, blue, alpha] = from;
    let weight = match mix(alpha, to[3], amount) {
        0 => 0,
        total => {
            let share = u32::from(to[3]) * u32::from(amount) / u32::from(total);
            u8::try_from(share).unwrap_or(u8::MAX)
        }
    };
    [
        mix(red, to[0], weight),
        mix(green, to[1], weight),
        mix(blue, to[2], weight),
        mix(alpha, to[3], amount),
    ]
}

impl Sampler {
    #[must_use]
    pub fn map(&self, place: impl Fn(Point) -> Point, zoom: f32) -> Self {
        let longer = |side: Point| Point {
            x: side.x * zoom,
            y: side.y * zoom,
        };
        Self {
            origin: place(self.origin),
            across: longer(self.across),
            down: longer(self.down),
            ..self.clone()
        }
    }

    pub fn at(&self, x: i32, y: i32) -> Rgba {
        let away = Point {
            x: to_f32(x) + 0.5 - self.origin.x,
            y: to_f32(y) + 0.5 - self.origin.y,
        };
        let share = |axis: Point| {
            (away.x * axis.x + away.y * axis.y)
                / (axis.x * axis.x + axis.y * axis.y).max(f32::MIN_POSITIVE)
        };
        let Some(level) = self.picture.0.get(self.level) else {
            return Rgba::CLEAR;
        };
        let u = share(self.across) * to_f32(level.width) - 0.5;
        let v = share(self.down) * to_f32(level.height) - 0.5;
        let (left, top) = (floor(u), floor(v));
        let (right_share, low_share) = (u - to_f32(left), v - to_f32(top));
        let row = |y: i32| {
            let (left, right) = (level.at(left, y), level.at(left.saturating_add(1), y));
            mix_pixels(left, right, right_share)
        };
        let [red, green, blue, alpha] = mix_pixels(row(top), row(top.saturating_add(1)), low_share);
        Rgba {
            red,
            green,
            blue,
            alpha,
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{Picture, PictureError, PictureLimits};

    const SMALL: [u8; 127] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 12, 0, 0, 0, 9, 2,
        3, 0, 0, 0, 123, 214, 37, 199, 0, 0, 0, 12, 80, 76, 84, 69, 255, 0, 0, 0, 255, 0, 0, 0,
        255, 9, 9, 9, 92, 113, 126, 134, 0, 0, 0, 3, 116, 82, 78, 83, 255, 255, 0, 215, 202, 13,
        65, 0, 0, 0, 31, 73, 68, 65, 84, 120, 218, 99, 96, 188, 203, 192, 36, 243, 153, 145, 225,
        46, 131, 44, 211, 103, 198, 3, 12, 12, 178, 23, 24, 208, 196, 0, 174, 236, 10, 46, 25, 52,
        79, 245, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn packed_pictures_open() {
        let picture = Picture::decode(&SMALL).expect("picture");
        let pixels = picture.0.first().map(|level| &level.pixels).expect("level");
        let print = pixels
            .iter()
            .flatten()
            .fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)
            });
        assert_eq!((pixels.len(), print), (108, 0x439F_2DF9_C475_D533));
    }

    #[test]
    fn damaged_pictures_are_refused_or_opened_but_never_crash() {
        let mut opened = 0;
        for place in 0..SMALL.len() {
            for bit in 0..8 {
                let mut damaged: Vec<u8> = SMALL.to_vec();
                if let Some(byte) = damaged.get_mut(place) {
                    *byte ^= 1 << bit;
                }
                opened += u32::from(Picture::decode(&damaged).is_ok());
            }
            let short = SMALL.get(..place).expect("start");
            assert!(Picture::decode(short).is_err() || place > SMALL.len() - 13);
        }
        assert!(opened > 0);
        assert_eq!(
            Picture::decode(b"GIF89a").err(),
            Some(PictureError::Unknown)
        );
    }

    #[test]
    fn a_shrunk_picture_matches_its_smaller_copy() {
        let whole = Picture::decode(&SMALL).expect("picture");
        for (level, side, pixels) in [(1, 6, usize::MAX), (1, usize::MAX, 30), (2, 3, usize::MAX)] {
            let limits = PictureLimits {
                pixels,
                side,
                ..PictureLimits::NONE
            };
            let small = Picture::decode_within(&SMALL, &limits).expect("picture");
            let (wanted, found) = (whole.0.get(level), small.0.first());
            let (wanted, found) = (wanted.expect("level"), found.expect("level"));
            assert_eq!((found.width, found.height), (wanted.width, wanted.height));
            assert_eq!(found.pixels, wanted.pixels);
        }
        let limits = PictureLimits {
            work: 30,
            ..PictureLimits::NONE
        };
        let refused = Picture::decode_within(&SMALL, &limits).err();
        assert_eq!(refused, Some(PictureError::TooLarge));
    }
}
