use alloc::vec;
use alloc::vec::Vec;

use crate::color::Rgba;
use crate::geometry::{PixelRect, Point};
use crate::num::{index, round, to_f32};
use crate::path::{Mask, Path};
use crate::scene::{Mark, Scene};
use crate::text::{Glyph, Typesetter};

const LARGEST_CORNER: i32 = 1024;

pub struct Canvas {
    size: PixelRect,
    pixels: Vec<u32>,
}

const fn mix(under: u8, over: u8, amount: u8) -> u8 {
    let (under, over, amount) = (under as u32, over as u32, amount as u32);
    let mixed = (over * amount + under * (255 - amount) + 127) / 255;
    mixed.to_le_bytes()[0]
}

impl Canvas {
    #[must_use]
    pub fn new(width: i32, height: i32) -> Self {
        let size = PixelRect {
            left: 0,
            top: 0,
            right: width.max(0),
            bottom: height.max(0),
        };
        Self {
            size,
            pixels: vec![0; index(size.width()) * index(size.height())],
        }
    }

    #[must_use]
    pub const fn bounds(&self) -> PixelRect {
        self.size
    }

    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    pub fn paint(
        &mut self,
        scene: &Scene,
        type_setter: &mut Typesetter,
        scale: f32,
        clip: PixelRect,
    ) {
        let clip = clip.intersect(self.size);
        for mark in &scene.marks {
            let clip = clip.intersect(mark.area());
            if clip.is_empty() {
                continue;
            }
            match mark {
                Mark::Fill {
                    area,
                    corner,
                    color,
                } => self.fill(*area, *corner, *color, clip),
                Mark::Text {
                    origin,
                    glyphs,
                    color,
                    ..
                } => {
                    for glyph in glyphs {
                        self.glyph(*glyph, *origin, *color, type_setter, scale, clip);
                    }
                }
            }
        }
    }

    fn glyph(
        &mut self,
        glyph: Glyph,
        origin: Point,
        color: Rgba,
        type_setter: &mut Typesetter,
        scale: f32,
        clip: PixelRect,
    ) {
        let Some(mask) = type_setter.mask(glyph.key) else {
            return;
        };
        let left = round((origin.x + glyph.origin.x) * scale);
        let top = round((origin.y + glyph.origin.y) * scale);
        let bounds = PixelRect {
            left: mask.bounds.left + left,
            top: mask.bounds.top + top,
            right: mask.bounds.right + left,
            bottom: mask.bounds.bottom + top,
        };
        let visible = bounds.intersect(clip);
        for y in visible.top..visible.bottom {
            for x in visible.left..visible.right {
                let coverage = mask.at(x - left, y - top);
                self.blend(x, y, color, coverage);
            }
        }
    }

    fn fill(&mut self, area: PixelRect, corner: i32, color: Rgba, clip: PixelRect) {
        let corner = corner.clamp(0, LARGEST_CORNER.min(area.width().min(area.height()) / 2));
        let mask = Path::top_leading_corner(to_f32(corner)).rasterize(|point| point);
        for y in clip.top..clip.bottom {
            let from_edge = (y - area.top).min(area.bottom - 1 - y);
            for x in clip.left..clip.right {
                let from_side = (x - area.left).min(area.right - 1 - x);
                let coverage = if from_edge < corner && from_side < corner {
                    mask.at(from_side, from_edge)
                } else {
                    u8::MAX
                };
                self.blend(x, y, color, coverage);
            }
        }
    }

    fn blend(&mut self, x: i32, y: i32, color: Rgba, coverage: u8) {
        let amount = mix(0, color.alpha, coverage);
        if amount == 0 {
            return;
        }
        let position = index(y) * index(self.size.width()) + index(x);
        if let Some(pixel) = self.pixels.get_mut(position) {
            let [_, red, green, blue] = pixel.to_be_bytes();
            *pixel = u32::from_be_bytes([
                u8::MAX,
                mix(red, color.red, amount),
                mix(green, color.green, amount),
                mix(blue, color.blue, amount),
            ]);
        }
    }
}

impl Mask {
    fn at(&self, x: i32, y: i32) -> u8 {
        let inside = x >= self.bounds.left && x < self.bounds.right && y >= self.bounds.top;
        if !inside {
            return 0;
        }
        let row = index(y - self.bounds.top);
        let position = row * index(self.bounds.width()) + index(x - self.bounds.left);
        self.coverage.get(position).copied().unwrap_or(0)
    }
}
