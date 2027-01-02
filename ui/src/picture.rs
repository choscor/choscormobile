use alloc::rc::Rc;
use alloc::vec::Vec;
use core::fmt;

use crate::canvas::{Canvas, mix};
use crate::color::Rgba;
use crate::geometry::{Point, Size};
use crate::num::{floor, round, to_f32};
use crate::{gif, jpeg, webp};
use choscormobile_unpack::zlib;

const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
const WEAVE: [[usize; 4]; 7] = [
    [0, 0, 8, 8],
    [4, 0, 8, 8],
    [0, 4, 4, 8],
    [2, 0, 4, 4],
    [0, 2, 2, 4],
    [1, 0, 2, 2],
    [0, 1, 1, 2],
];
const NEAR: f32 = 0.01;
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
    whole: Option<(i32, i32)>,
}

struct Header {
    width: usize,
    height: usize,
    depth: u8,
    kind: u8,
    is_woven: bool,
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
            Self::Unknown => "the picture is not a PNG, JPEG, WebP or GIF file",
            Self::TooLarge => "the picture is larger than 16 million pixels",
            Self::Unusual => "this kind of picture is not supported",
            Self::Damaged => "the picture is damaged",
        })
    }
}

impl Picture {
    pub fn decode(file: &[u8]) -> Result<Self, PictureError> {
        Self::decode_within(file, &PictureLimits::NONE)
    }

    pub fn decode_within(file: &[u8], limits: &PictureLimits) -> Result<Self, PictureError> {
        let photo = if file.starts_with(&jpeg::SIGNATURE) {
            Some(jpeg::decode(file, limits)?)
        } else if webp::is_webp(file) {
            Some(webp::decode(file, limits)?)
        } else if gif::is_gif(file) {
            Some(gif::decode(file, limits)?)
        } else {
            None
        };
        if let Some(photo) = photo {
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
        let shrink = if header.is_woven {
            1
        } else {
            limits.shrink(header.width, header.height)
        };
        let pixels = if header.is_woven {
            header.woven(&packed, palette, clear)
        } else {
            zlib(&packed, header.size())
                .and_then(|mut rows| header.pixels(&mut rows, palette, clear, shrink))
        };
        let pixels = pixels.ok_or(PictureError::Damaged)?;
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
        Self::of(Level::copied(canvas))
    }

    #[must_use]
    pub fn live(canvas: &Canvas) -> Self {
        Self([Level::copied(canvas)].into())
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
            whole: None,
        }
        .settled()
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
        let Some((width, (height, &[depth, kind, 0, 0, woven @ 0..=1]))) = parts else {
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
            is_woven: woven == 1,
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

    fn size(&self) -> usize {
        (self.stride() + 1) * self.height
    }

    fn woven(&self, packed: &[u8], palette: &[u8], clear: &[u8]) -> Option<Vec<[u8; 4]>> {
        let passes = WEAVE.map(|[left, top, across, down]| Self {
            width: self.width.saturating_sub(left).div_ceil(across),
            height: self.height.saturating_sub(top).div_ceil(down),
            ..*self
        });
        let passes = || passes.iter().zip(WEAVE).filter(|(pass, _)| pass.width > 0);
        let total = passes().map(|(pass, _)| pass.size()).sum();
        let mut rows = zlib(packed, total)?;
        let mut rest = rows.as_mut_slice();
        let mut out = alloc::vec![[0; 4]; self.width * self.height];
        for (pass, [left, top, across, down]) in passes() {
            let (part, next) = rest.split_at_mut_checked(pass.size())?;
            rest = next;
            let pixels = pass.pixels(part, palette, clear, 1)?;
            let lines = out.chunks_exact_mut(self.width).skip(top).step_by(down);
            for (line, pixels) in lines.zip(pixels.chunks_exact(pass.width)) {
                let places = line.iter_mut().skip(left).step_by(across);
                places
                    .zip(pixels)
                    .for_each(|(place, pixel)| *place = *pixel);
            }
        }
        Some(out)
    }

    fn pixels(
        &self,
        rows: &mut [u8],
        palette: &[u8],
        clear: &[u8],
        shrink: usize,
    ) -> Option<Vec<[u8; 4]>> {
        let bits = self.channels() * usize::from(self.depth);
        let stride = self.stride();
        let step = bits.div_ceil(8);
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
    fn copied(canvas: &Canvas) -> Self {
        let bounds = canvas.bounds();
        let pixels = canvas.pixels().iter().map(|pixel| {
            let [alpha, red, green, blue] = pixel.to_be_bytes();
            [red, green, blue, alpha]
        });
        Self {
            width: bounds.width(),
            height: bounds.height(),
            pixels: pixels.collect(),
        }
    }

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
        .settled()
    }

    fn settled(mut self) -> Self {
        let close = |value: f32, wanted: f32| (value - wanted).abs() < NEAR;
        let (left, top) = (round(self.origin.x), round(self.origin.y));
        let fits = self.picture.0.get(self.level).is_some_and(|level| {
            close(self.across.x, to_f32(level.width)) && close(self.down.y, to_f32(level.height))
        });
        let is_upright = close(self.across.y, 0.0) && close(self.down.x, 0.0);
        let is_whole = close(self.origin.x, to_f32(left)) && close(self.origin.y, to_f32(top));
        self.whole = (fits && is_upright && is_whole).then_some((left, top));
        self
    }

    pub fn at(&self, x: i32, y: i32) -> Rgba {
        if let Some((left, top)) = self.whole
            && let Some(level) = self.picture.0.get(self.level)
        {
            let [red, green, blue, alpha] = level.at(x - left, y - top);
            return Rgba {
                red,
                green,
                blue,
                alpha,
            };
        }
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

    const WOVEN: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 19, 0, 0, 0, 18, 4,
        3, 0, 0, 1, 60, 37, 200, 204, 0, 0, 0, 15, 80, 76, 84, 69, 200, 30, 40, 20, 90, 220, 250,
        240, 10, 255, 255, 255, 0, 60, 10, 171, 205, 149, 12, 0, 0, 0, 151, 73, 68, 65, 84, 8, 215,
        37, 140, 209, 17, 195, 32, 12, 67, 5, 100, 0, 99, 50, 0, 96, 6, 128, 226, 1, 156, 52, 251,
        207, 84, 183, 253, 144, 238, 157, 207, 79, 72, 0, 17, 90, 69, 194, 192, 70, 120, 0, 129,
        33, 38, 79, 55, 228, 14, 28, 155, 160, 74, 0, 95, 235, 64, 150, 118, 19, 184, 196, 116, 34,
        106, 73, 13, 200, 247, 187, 2, 126, 241, 150, 175, 25, 36, 149, 137, 60, 138, 78, 176, 50,
        77, 244, 57, 170, 65, 214, 175, 105, 52, 131, 107, 69, 121, 151, 232, 24, 88, 140, 77, 254,
        184, 239, 98, 227, 246, 145, 220, 87, 144, 75, 139, 127, 114, 211, 32, 235, 139, 92, 229,
        9, 35, 204, 65, 168, 125, 91, 215, 184, 29, 187, 40, 177, 186, 71, 216, 251, 4, 191, 248,
        154, 246, 1, 29, 52, 21, 121, 130, 3, 13, 145, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
        130,
    ];
    const WHOLE: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 19, 0, 0, 0, 18, 4,
        3, 0, 0, 0, 75, 34, 248, 90, 0, 0, 0, 15, 80, 76, 84, 69, 200, 30, 40, 20, 90, 220, 250,
        240, 10, 255, 255, 255, 0, 60, 10, 171, 205, 149, 12, 0, 0, 0, 135, 73, 68, 65, 84, 120,
        218, 37, 204, 177, 77, 195, 0, 20, 5, 192, 251, 47, 148, 41, 190, 75, 42, 140, 196, 0, 145,
        232, 129, 209, 217, 128, 176, 0, 50, 73, 3, 5, 40, 73, 29, 219, 20, 220, 0, 183, 161, 238,
        31, 190, 30, 111, 191, 159, 67, 95, 244, 58, 17, 244, 214, 140, 168, 66, 55, 177, 162, 137,
        40, 157, 179, 122, 114, 211, 213, 62, 212, 250, 254, 147, 51, 203, 103, 27, 72, 115, 36,
        39, 162, 214, 145, 223, 38, 250, 194, 186, 191, 122, 73, 45, 221, 194, 176, 79, 31, 250,
        90, 93, 70, 89, 70, 70, 54, 147, 28, 74, 157, 152, 201, 168, 222, 24, 254, 135, 121, 199,
        93, 145, 193, 241, 213, 50, 217, 238, 254, 0, 122, 4, 39, 104, 63, 102, 180, 83, 0, 0, 0,
        0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    const LINES: &[u8] = &[
        71, 73, 70, 56, 55, 97, 19, 0, 18, 0, 130, 0, 0, 200, 30, 40, 20, 90, 220, 250, 240, 10,
        255, 255, 255, 0, 60, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 0, 0, 0, 0, 19, 0, 18, 0, 0, 8,
        161, 0, 1, 8, 20, 24, 64, 64, 128, 1, 4, 0, 8, 64, 56, 96, 128, 194, 132, 3, 3, 72, 108,
        72, 160, 96, 195, 131, 15, 7, 2, 144, 184, 48, 161, 197, 141, 14, 5, 64, 220, 88, 176, 227,
        70, 145, 10, 67, 142, 60, 105, 82, 0, 202, 133, 0, 8, 140, 228, 72, 209, 32, 194, 135, 4,
        68, 6, 32, 233, 178, 161, 0, 144, 21, 23, 98, 36, 89, 114, 192, 78, 139, 21, 17, 98, 148,
        200, 209, 160, 199, 142, 3, 116, 58, 100, 234, 242, 224, 211, 139, 74, 167, 150, 60, 120,
        179, 36, 72, 160, 94, 59, 62, 245, 168, 50, 44, 69, 129, 45, 29, 202, 44, 168, 112, 225,
        205, 158, 9, 221, 234, 108, 219, 80, 41, 210, 148, 15, 75, 186, 173, 120, 50, 107, 220,
        160, 110, 141, 94, 37, 16, 53, 104, 210, 186, 1, 32, 90, 52, 40, 53, 102, 64, 0, 59,
    ];
    const WOVEN_LINES: &[u8] = &[
        71, 73, 70, 56, 55, 97, 19, 0, 18, 0, 130, 0, 0, 200, 30, 40, 20, 90, 220, 250, 240, 10,
        255, 255, 255, 0, 60, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 0, 0, 0, 0, 19, 0, 18, 0, 64, 8,
        160, 0, 1, 8, 20, 24, 64, 64, 128, 1, 4, 0, 8, 64, 56, 96, 128, 66, 2, 1, 34, 22, 52, 152,
        176, 32, 67, 1, 16, 29, 10, 88, 216, 48, 64, 197, 133, 4, 6, 96, 44, 8, 113, 32, 128, 137,
        8, 21, 98, 84, 232, 144, 0, 129, 141, 44, 83, 178, 76, 184, 16, 128, 203, 0, 38, 35, 130,
        60, 89, 243, 224, 67, 156, 58, 57, 10, 56, 137, 208, 162, 207, 160, 7, 83, 78, 36, 74, 148,
        38, 199, 162, 22, 105, 106, 44, 57, 80, 98, 67, 136, 28, 125, 174, 36, 136, 242, 163, 212,
        135, 85, 45, 34, 52, 152, 18, 227, 203, 138, 65, 7, 0, 5, 121, 48, 227, 73, 164, 74, 179,
        22, 117, 184, 20, 164, 87, 166, 35, 135, 110, 188, 170, 178, 108, 195, 188, 123, 139, 242,
        156, 75, 51, 99, 67, 181, 9, 7, 27, 28, 217, 50, 32, 0, 59,
    ];
    const EXACT: &[u8] = &[
        82, 73, 70, 70, 154, 0, 0, 0, 87, 69, 66, 80, 86, 80, 56, 76, 142, 0, 0, 0, 47, 18, 64, 4,
        0, 14, 9, 141, 36, 73, 146, 196, 100, 145, 44, 146, 229, 15, 224, 24, 124, 149, 115, 24,
        194, 67, 33, 185, 130, 182, 109, 152, 130, 40, 127, 60, 197, 244, 54, 33, 1, 209, 45, 241,
        127, 143, 47, 250, 63, 1, 95, 242, 253, 97, 191, 12, 191, 255, 111, 208, 25, 237, 242, 0,
        26, 166, 252, 207, 76, 153, 253, 4, 187, 210, 125, 232, 181, 43, 15, 76, 51, 76, 151, 44,
        20, 54, 93, 49, 76, 108, 57, 40, 51, 24, 44, 7, 57, 220, 135, 13, 15, 241, 218, 240, 88,
        177, 24, 182, 206, 60, 121, 22, 182, 78, 211, 206, 116, 54, 97, 221, 177, 203, 133, 110,
        106, 224, 234, 194, 158, 208, 7, 115, 169, 228, 112, 97, 65, 149, 244, 25, 11, 54,
    ];
    const ROUGH: &[u8] = &[
        82, 73, 70, 70, 46, 1, 0, 0, 87, 69, 66, 80, 86, 80, 56, 88, 10, 0, 0, 0, 16, 0, 0, 0, 18,
        0, 0, 17, 0, 0, 65, 76, 80, 72, 19, 0, 0, 0, 1, 32, 8, 4, 49, 25, 109, 180, 209, 38, 10,
        32, 34, 50, 84, 245, 81, 215, 1, 0, 86, 80, 56, 32, 244, 0, 0, 0, 48, 6, 0, 157, 1, 42, 19,
        0, 18, 0, 62, 237, 108, 171, 81, 41, 165, 163, 162, 168, 10, 169, 48, 29, 137, 108, 0, 157,
        50, 132, 117, 102, 130, 241, 87, 160, 1, 3, 136, 70, 50, 42, 239, 78, 149, 193, 87, 43, 46,
        65, 25, 166, 30, 74, 11, 198, 7, 112, 0, 254, 229, 117, 52, 91, 26, 203, 93, 122, 36, 126,
        167, 21, 193, 6, 70, 197, 9, 247, 198, 224, 215, 44, 163, 230, 31, 243, 104, 149, 221, 255,
        153, 122, 186, 33, 127, 156, 34, 53, 0, 189, 47, 159, 40, 12, 93, 53, 199, 250, 127, 154,
        199, 254, 9, 243, 136, 49, 242, 93, 9, 135, 132, 99, 103, 140, 18, 210, 63, 183, 245, 232,
        253, 191, 175, 63, 165, 200, 244, 207, 240, 140, 244, 226, 132, 95, 245, 173, 25, 0, 246,
        15, 39, 241, 255, 252, 52, 248, 51, 200, 2, 236, 220, 187, 169, 105, 242, 177, 233, 77, 45,
        156, 28, 71, 158, 60, 201, 28, 41, 229, 202, 207, 224, 169, 9, 219, 173, 209, 205, 164,
        207, 254, 55, 243, 251, 142, 67, 170, 160, 33, 58, 161, 221, 111, 214, 158, 71, 107, 175,
        139, 158, 31, 185, 148, 96, 83, 219, 61, 176, 237, 103, 32, 225, 201, 229, 47, 34, 44, 233,
        73, 48, 221, 192, 68, 211, 219, 124, 150, 45, 78, 88, 68, 132, 0, 0, 0,
    ];

    fn opened(file: &[u8]) -> Option<(Vec<[u8; 4]>, u64)> {
        let picture = Picture::decode(file).ok()?;
        let pixels = picture.0.first()?.pixels.clone();
        let print = pixels
            .iter()
            .flatten()
            .fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)
            });
        Some((pixels, print))
    }

    #[test]
    fn every_kind_of_file_holds_the_same_picture() {
        let whole = opened(WHOLE).expect("picture");
        assert_eq!((whole.0.len(), whole.1), (342, 0xE50D_3517_FCD8_5D2C));
        for file in [WOVEN, LINES, WOVEN_LINES, EXACT] {
            assert_eq!(opened(file).as_ref(), Some(&whole));
        }
        let (pixels, print) = opened(ROUGH).expect("picture");
        assert_eq!((pixels.len(), print), (342, 0xBC83_4698_31D3_2B30));
    }

    #[test]
    fn damaged_files_of_every_kind_never_crash() {
        let mut state = 7_u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            usize::try_from(state >> 8).expect("number")
        };
        let mut count = 0;
        for file in [WOVEN, LINES, WOVEN_LINES, EXACT, ROUGH] {
            for place in 0..file.len() {
                let mut damaged = file.to_vec();
                for _ in 0..=place % 3 {
                    let length = damaged.len() - 30;
                    *damaged.get_mut(30 + next() % length).expect("byte") = next().to_le_bytes()[0];
                }
                count += u32::from(opened(&damaged).is_some());
                count += u32::from(opened(file.get(..place).expect("start")).is_some());
            }
        }
        assert!(count > 100);
    }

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
        assert_eq!(Picture::decode(b"BM").err(), Some(PictureError::Unknown));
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
