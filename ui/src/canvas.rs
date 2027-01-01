use alloc::vec;
use alloc::vec::Vec;

use crate::color::Rgba;
use crate::geometry::{PixelRect, Point};
use crate::num::{index, round, to_f32};
use crate::path::{Mask, Path};
use crate::scene::{Scene, Shape};
use crate::text::{Glyph, Typesetter};

const LARGEST_CORNER: i32 = 1024;

pub struct Canvas {
    size: PixelRect,
    pixels: Vec<u32>,
}

struct RoundedRect {
    area: PixelRect,
    corner: i32,
    mask: Mask,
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
            let clip = clip.intersect(mark.visible);
            if clip.is_empty() {
                continue;
            }
            match &mark.shape {
                Shape::Fill { corner } => {
                    let outer = RoundedRect::new(mark.area, *corner);
                    self.cover(mark.color, clip, |x, y| outer.coverage(x, y));
                }
                Shape::Border { corner, width } => {
                    let outer = RoundedRect::new(mark.area, *corner);
                    let inner = RoundedRect::new(mark.area.shrink(*width), corner - width);
                    self.cover(mark.color, clip, |x, y| {
                        mix(0, outer.coverage(x, y), u8::MAX - inner.coverage(x, y))
                    });
                }
                Shape::Glyphs { origin, glyphs } => {
                    for glyph in glyphs {
                        self.glyph(*glyph, *origin, mark.color, type_setter, scale, clip);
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

    fn cover(&mut self, color: Rgba, clip: PixelRect, coverage: impl Fn(i32, i32) -> u8) {
        for y in clip.top..clip.bottom {
            for x in clip.left..clip.right {
                self.blend(x, y, color, coverage(x, y));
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

impl RoundedRect {
    fn new(area: PixelRect, corner: i32) -> Self {
        let most = LARGEST_CORNER.min(area.width().min(area.height()) / 2);
        let corner = corner.clamp(0, most);
        let mask = Path::top_leading_corner(to_f32(corner)).rasterize(|point| point);
        Self { area, corner, mask }
    }

    fn coverage(&self, x: i32, y: i32) -> u8 {
        let across = (x - self.area.left).min(self.area.right - 1 - x);
        let down = (y - self.area.top).min(self.area.bottom - 1 - y);
        if across < 0 || down < 0 {
            0
        } else if across < self.corner && down < self.corner {
            self.mask.at(across, down)
        } else {
            u8::MAX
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
