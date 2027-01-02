use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use crate::bend::Matrix;
use crate::canvas::{Canvas, mix};
use crate::color::Rgba;
use crate::geometry::{PixelRect, Point};
use crate::num::{cosine, coverage, floor, index, round, sine, square_root, to_f32};

const PASSES: usize = 3;
const RED: f32 = 0.2126;
const GREEN: f32 = 0.7152;
const BLUE: f32 = 0.0722;

type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    pub blur: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
    pub inverted: f32,
    pub multiply: Rgba,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blending {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Dodge,
    Burn,
    SoftLight,
    HardLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    Atop,
    Under,
    Erase,
    Darker,
    Lighter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finish {
    pub effects: Effects,
    pub blending: Blending,
    pub bend: Option<Box<Matrix>>,
}

impl Effects {
    pub const NONE: Self = Self {
        blur: 0.0,
        brightness: 0.0,
        contrast: 1.0,
        saturation: 1.0,
        hue: 0.0,
        inverted: 0.0,
        multiply: Rgba::from_hex(0xFFFF_FFFF),
    };

    fn recolors(&self) -> bool {
        *self
            != Self {
                blur: self.blur,
                ..Self::NONE
            }
    }

    fn color(&self, color: Rgb) -> Rgb {
        let [red, green, blue] =
            color.map(|part| (part + self.brightness - 0.5) * self.contrast + 0.5);
        let grey = RED * red + GREEN * green + BLUE * blue;
        let color = [red, green, blue].map(|part| grey + (part - grey) * self.saturation);
        let turned = if self.hue == 0.0 {
            color
        } else {
            turn(color, self.hue)
        };
        let tint = [self.multiply.red, self.multiply.green, self.multiply.blue];
        let mut shown = [0.0; 3];
        for ((shown, part), tint) in shown.iter_mut().zip(turned).zip(tint) {
            let part = part.clamp(0.0, 1.0);
            let part = part + (1.0 - 2.0 * part) * self.inverted;
            *shown = part * f32::from(tint) / 255.0;
        }
        shown
    }
}

fn turn([red, green, blue]: Rgb, degrees: f32) -> Rgb {
    let (cosine, sine) = (cosine(degrees), sine(degrees));
    let weigh = |own: Rgb, along: Rgb, across: Rgb| {
        let sum = |weights: Rgb| weights[0] * red + weights[1] * green + weights[2] * blue;
        sum(own) + cosine * sum(along) + sine * sum(across)
    };
    let grey = [0.213, 0.715, 0.072];
    [
        weigh(grey, [0.787, -0.715, -0.072], [-0.213, -0.715, 0.928]),
        weigh(grey, [-0.213, 0.285, -0.072], [0.143, 0.140, -0.283]),
        weigh(grey, [-0.213, -0.715, 0.928], [-0.787, 0.715, 0.072]),
    ]
}

pub fn box_radius(blur: f32) -> i32 {
    if blur <= 0.0 {
        0
    } else {
        round(blur - 0.5).max(1)
    }
}

pub fn blur_reach(blur: f32) -> i32 {
    box_radius(blur) * 3
}

impl Canvas {
    pub fn soften(&mut self, blur: f32, keeps_edges: bool) {
        let radius = box_radius(blur);
        if radius == 0 {
            return;
        }
        let (width, height) = (index(self.size.width()), index(self.size.height()));
        let mut line = vec![0; width.max(height)];
        for _ in 0..PASSES {
            for row in self.pixels.chunks_exact_mut(width.max(1)) {
                smooth(row, 1, &mut line[..width], radius, keeps_edges);
            }
            for column in 0..width {
                let pixels = &mut self.pixels[column..];
                smooth(pixels, width, &mut line[..height], radius, keeps_edges);
            }
        }
    }

    pub fn recolor(&mut self, effects: &Effects) {
        if !effects.recolors() {
            return;
        }
        for pixel in &mut self.pixels {
            let [alpha, color @ ..] = pixel.to_be_bytes();
            if alpha > 0 {
                *pixel = join(alpha, effects.color(plain(alpha, color)));
            }
        }
    }

    pub fn keep_within(&mut self, mask: &Self) {
        for (pixel, mask) in self.pixels.iter_mut().zip(&mask.pixels) {
            let [alpha, ..] = mask.to_be_bytes();
            *pixel = u32::from_be_bytes(pixel.to_be_bytes().map(|part| mix(0, part, alpha)));
        }
    }

    #[must_use]
    pub fn bent(&self, back: &Matrix, area: PixelRect) -> Self {
        let mut pixels = Vec::with_capacity(index(area.width()) * index(area.height()));
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let middle = Point {
                    x: to_f32(x) + 0.5,
                    y: to_f32(y) + 0.5,
                };
                pixels.push(back.point(middle).map_or(0, |from| self.between(from)));
            }
        }
        Self::holding(area, pixels)
    }

    fn between(&self, Point { x, y }: Point) -> u32 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (left, top) = (floor(x), floor(y));
        let (right, bottom) = (left.saturating_add(1), top.saturating_add(1));
        let whole = self.size;
        if right < whole.left || bottom < whole.top || left >= whole.right || top >= whole.bottom {
            return 0;
        }
        let pixel = |x: i32, y: i32| {
            if x < whole.left || y < whole.top || x >= whole.right || y >= whole.bottom {
                0
            } else {
                self.pixel(x, y)
            }
        };
        let (across, down) = (share(x - to_f32(left)), share(y - to_f32(top)));
        let upper = blend(pixel(left, top), pixel(right, top), across);
        let lower = blend(pixel(left, bottom), pixel(right, bottom), across);
        blend(upper, lower, down)
    }

    pub fn lay(&mut self, upper: &Self, clip: PixelRect, opacity: u8, blending: Blending) {
        let clip = clip.intersect(upper.size).intersect(self.size);
        for y in clip.top..clip.bottom {
            for x in clip.left..clip.right {
                let over = upper.pixel(x, y).to_be_bytes();
                let over = over.map(|part| mix(0, part, opacity));
                if let Some(under) = self.pixel_mut(x, y)
                    && over[0] > 0
                {
                    *under = blending.join(under.to_be_bytes(), over);
                }
            }
        }
    }
}

fn share(part: f32) -> u32 {
    u32::try_from(round(part * 256.0)).unwrap_or(0).min(256)
}

const fn blend(first: u32, second: u32, amount: u32) -> u32 {
    const EVEN: u32 = 0x00FF_00FF;
    const HALF: u32 = 0x0080_0080;
    let rest = 256 - amount;
    let low = ((first & EVEN) * rest + (second & EVEN) * amount + HALF) >> 8;
    let high = ((first >> 8) & EVEN) * rest + ((second >> 8) & EVEN) * amount + HALF;
    (low & EVEN) | (high & !EVEN)
}

fn smooth(pixels: &mut [u32], step: usize, line: &mut [u32], radius: i32, keeps_edges: bool) {
    let length = line.len();
    for (kept, pixel) in line.iter_mut().zip(pixels.iter().step_by(step)) {
        *kept = *pixel;
    }
    let radius = index(radius);
    let whole = u64::try_from(radius * 2 + 1).unwrap_or(u64::MAX);
    let mut sums = [0_u64; 2];
    let mut count = 0;
    for kept in line.iter().take(radius) {
        add(&mut sums, *kept);
        count += 1;
    }
    let (mut share, mut inverse) = (whole, INVERSE.div_ceil(whole));
    for (place, pixel) in pixels.iter_mut().step_by(step).take(length).enumerate() {
        if let Some(next) = line.get(place + radius) {
            add(&mut sums, *next);
            count += 1;
        }
        if let Some(last) = place.checked_sub(radius + 1) {
            let last = lanes(line[last]);
            sums = [sums[0] - last[0], sums[1] - last[1]];
            count -= 1;
        }
        if keeps_edges && count != share {
            (share, inverse) = (count, INVERSE.div_ceil(count));
        }
        let part = |sum: u64| (((sum & 0xFFFF_FFFF) + share / 2) * inverse) >> INVERSE.ilog2();
        let pair = |sums: u64| part(sums >> 32) << 16 | part(sums);
        let found = pair(sums[0]) << 8 | pair(sums[1]);
        *pixel = u32::try_from(found).unwrap_or(u32::MAX);
    }
}

const INVERSE: u64 = 1 << 40;

fn lanes(pixel: u32) -> [u64; 2] {
    let pixel = u64::from(pixel);
    let pair = |pixel: u64| (pixel >> 16 & 0xFF) << 32 | pixel & 0xFF;
    [pair(pixel >> 8), pair(pixel)]
}

fn add(sums: &mut [u64; 2], pixel: u32) {
    let [first, second] = lanes(pixel);
    sums[0] += first;
    sums[1] += second;
}

fn plain(alpha: u8, color: [u8; 3]) -> Rgb {
    let alpha = f32::from(alpha);
    color.map(|part| (f32::from(part) / alpha).min(1.0))
}

fn join(alpha: u8, color: Rgb) -> u32 {
    let [red, green, blue] = color.map(|part| mix(0, coverage(part.clamp(0.0, 1.0)), alpha));
    u32::from_be_bytes([alpha, red, green, blue])
}

fn shine(color: Rgb) -> f32 {
    0.3 * color[0] + 0.59 * color[1] + 0.11 * color[2]
}

fn with_shine(color: Rgb, wanted: f32) -> Rgb {
    let shift = wanted - shine(color);
    let color = color.map(|part| part + shift);
    let least = color.into_iter().fold(f32::INFINITY, f32::min);
    let most = color.into_iter().fold(f32::NEG_INFINITY, f32::max);
    color.map(|part| {
        if least < 0.0 {
            wanted + (part - wanted) * wanted / (wanted - least)
        } else if most > 1.0 {
            wanted + (part - wanted) * (1.0 - wanted) / (most - wanted)
        } else {
            part
        }
    })
}

fn strength(color: Rgb) -> f32 {
    let least = color.into_iter().fold(f32::INFINITY, f32::min);
    color.into_iter().fold(0.0, f32::max) - least
}

fn with_strength(color: Rgb, wanted: f32) -> Rgb {
    let least = color.into_iter().fold(f32::INFINITY, f32::min);
    let own = strength(color);
    color.map(|part| {
        if own > 0.0 {
            (part - least) * wanted / own
        } else {
            0.0
        }
    })
}

impl Blending {
    fn join(self, under: [u8; 4], over: [u8; 4]) -> u32 {
        let [under_alpha, over_alpha] = [under[0], over[0]];
        let keep = |parts: [u8; 4], share: u8| parts.map(|part| mix(0, part, share));
        let sum = |one: [u8; 4], other: [u8; 4]| {
            let mut sum = one;
            for (sum, other) in sum.iter_mut().zip(other) {
                *sum = sum.saturating_add(other);
            }
            u32::from_be_bytes(sum)
        };
        match self {
            Self::Normal => sum(over, keep(under, 255 - over_alpha)),
            Self::Atop => sum(keep(over, under_alpha), keep(under, 255 - over_alpha)),
            Self::Under => sum(under, keep(over, 255 - under_alpha)),
            Self::Erase => u32::from_be_bytes(keep(under, 255 - over_alpha)),
            Self::Lighter => sum(over, under),
            _ if under_alpha == 0 => u32::from_be_bytes(over),
            _ => {
                let [_, under_color @ ..] = under;
                let [_, over_color @ ..] = over;
                let below = plain(under_alpha, under_color);
                let above = plain(over_alpha, over_color);
                let mixed = self.mix(below, above);
                let shared = mix(0, over_alpha, under_alpha);
                let both = join(shared, mixed).to_be_bytes();
                let rest = sum(keep(over, 255 - under_alpha), keep(under, 255 - over_alpha));
                sum(both, rest.to_be_bytes())
            }
        }
    }

    fn mix(self, under: Rgb, over: Rgb) -> Rgb {
        match self {
            Self::Hue => with_shine(with_strength(over, strength(under)), shine(under)),
            Self::Saturation => with_shine(with_strength(under, strength(over)), shine(under)),
            Self::Color => with_shine(over, shine(under)),
            Self::Luminosity => with_shine(under, shine(over)),
            _ => {
                let mut mixed = over;
                for (mixed, under) in mixed.iter_mut().zip(under) {
                    *mixed = self.part(under, *mixed);
                }
                mixed
            }
        }
    }

    fn part(self, under: f32, over: f32) -> f32 {
        let hard = |under: f32, over: f32| {
            if over <= 0.5 {
                2.0 * under * over
            } else {
                1.0 - 2.0 * (1.0 - under) * (1.0 - over)
            }
        };
        match self {
            Self::Multiply => under * over,
            Self::Screen => under + over - under * over,
            Self::Overlay => hard(over, under),
            Self::HardLight => hard(under, over),
            Self::Darken => under.min(over),
            Self::Lighten => under.max(over),
            Self::Dodge if under <= 0.0 => 0.0,
            Self::Dodge if over >= 1.0 => 1.0,
            Self::Dodge => (under / (1.0 - over)).min(1.0),
            Self::Burn if under >= 1.0 => 1.0,
            Self::Burn if over <= 0.0 => 0.0,
            Self::Burn => 1.0 - ((1.0 - under) / over).min(1.0),
            Self::SoftLight if over <= 0.5 => under - (1.0 - 2.0 * over) * under * (1.0 - under),
            Self::SoftLight => {
                let curve = if under <= 0.25 {
                    ((16.0 * under - 12.0) * under + 4.0) * under
                } else {
                    square_root(under)
                };
                under + (2.0 * over - 1.0) * (curve - under)
            }
            Self::Difference => (under - over).max(over - under),
            Self::Exclusion => under + over - 2.0 * under * over,
            Self::Darker => (under + over - 1.0).max(0.0),
            _ => over,
        }
    }
}

pub fn blank(area: PixelRect) -> Vec<u32> {
    vec![0; index(area.width()) * index(area.height())]
}
