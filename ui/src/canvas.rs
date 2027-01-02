use alloc::vec;
use alloc::vec::Vec;

use crate::color::Rgba;
use crate::effect::{Blending, Finish, blank, blur_reach};
use crate::geometry::{PixelRect, Point};
use crate::num::{coverage, index, round, square_root, to_f32};
use crate::paint::Pattern;
use crate::path::{Mask, Path};
use crate::scene::{Clip, Mark, Scene, Shape};
use crate::text::{Glyph, Typesetter};

#[cfg(test)]
mod tests;

const LARGEST_CORNER: i32 = 1024;

pub struct Canvas {
    pub(crate) size: PixelRect,
    pub(crate) pixels: Vec<u32>,
    is_pane: bool,
}

struct Pane {
    canvas: Canvas,
    mask: Option<Canvas>,
}

struct Ink<'a> {
    color: Rgba,
    pattern: Option<&'a Pattern>,
    clip: Option<&'a RoundedRect>,
}

struct RoundedRect {
    area: PixelRect,
    corner: i32,
    mask: Mask,
    is_sharp: [bool; 4],
}

pub const fn mix(under: u8, over: u8, amount: u8) -> u8 {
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
            pixels: vec![0xFF00_0000; index(size.width()) * index(size.height())],
            is_pane: false,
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

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        &mut self.pixels
    }

    pub fn paint(
        &mut self,
        scene: &Scene,
        type_setter: &mut Typesetter,
        scale: f32,
        clip: PixelRect,
    ) {
        let whole = clip.intersect(self.size);
        let mut panes: Vec<Pane> = Vec::new();
        for mark in &scene.marks {
            let canvas = match panes.last_mut() {
                Some(pane) => pane.mask.as_mut().unwrap_or(&mut pane.canvas),
                None => &mut *self,
            };
            let clip = mark
                .visible
                .intersect(if canvas.is_pane { canvas.size } else { whole });
            match &mark.shape {
                Shape::Open { reach } => {
                    let area = if clip.is_empty() {
                        PixelRect::default()
                    } else if !mark.area.is_empty() {
                        mark.area
                    } else {
                        clip.shrink(-reach).intersect(mark.visible)
                    };
                    panes.push(Pane {
                        canvas: Self::pane(area),
                        mask: None,
                    });
                }
                Shape::Cut => {
                    if let Some(pane) = panes.last_mut() {
                        pane.mask = Some(Self::pane(pane.canvas.size));
                    }
                }
                Shape::Close(finish) => {
                    let Some(pane) = panes.pop() else {
                        continue;
                    };
                    let mut upper = pane.finished(finish);
                    let canvas = match panes.last_mut() {
                        Some(pane) => pane.mask.as_mut().unwrap_or(&mut pane.canvas),
                        None => &mut *self,
                    };
                    let clip = if canvas.is_pane { canvas.size } else { whole };
                    if let Some(back) = &finish.bend {
                        upper = upper.bent(back, mark.visible.intersect(clip));
                    }
                    if let Some(clip) = mark.clip {
                        upper.round_off(&RoundedRect::clipping(clip));
                    }
                    canvas.lay(&upper, clip, mark.color.alpha, finish.blending);
                }
                _ if clip.is_empty() => {}
                _ => canvas.draw(mark, type_setter, scale, clip),
            }
        }
    }

    pub fn slide(&mut self, rows: i32) {
        let wide = index(self.size.width());
        let whole = self.pixels.len();
        let moved = (index(rows.abs()) * wide).min(whole);
        if rows > 0 {
            self.pixels.copy_within(moved.., 0);
        } else {
            self.pixels.copy_within(..whole - moved, moved);
        }
    }

    pub fn take(&mut self, other: &Self) {
        if self.pixels.len() == other.pixels.len() {
            self.pixels.copy_from_slice(&other.pixels);
        }
    }

    fn pane(area: PixelRect) -> Self {
        Self::holding(area, blank(area))
    }

    pub const fn holding(area: PixelRect, pixels: Vec<u32>) -> Self {
        Self {
            size: area,
            pixels,
            is_pane: true,
        }
    }

    fn round_off(&mut self, outline: &RoundedRect) {
        let PixelRect {
            left,
            top,
            right,
            bottom,
        } = self.size;
        let places = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
        for (pixel, (x, y)) in self.pixels.iter_mut().zip(places) {
            let kept = outline.coverage(x, y);
            *pixel = u32::from_be_bytes(pixel.to_be_bytes().map(|part| mix(0, part, kept)));
        }
    }

    fn draw(&mut self, mark: &Mark, type_setter: &mut Typesetter, scale: f32, clip: PixelRect) {
        let rounded = mark.clip.map(RoundedRect::clipping);
        let ink = Ink {
            color: mark.color,
            pattern: mark.pattern.as_ref(),
            clip: rounded.as_ref(),
        };
        match &mark.shape {
            Shape::Fill { corner } => {
                let outer = RoundedRect::new(mark.area, *corner);
                self.fill(&ink, clip, &outer);
            }
            Shape::Border { corner, width } => {
                let outer = RoundedRect::new(mark.area, *corner);
                let inner = RoundedRect::new(mark.area.shrink(*width), corner - width);
                for side in sides(mark.area, outer.corner.max(*width)) {
                    self.cover(&ink, side.intersect(clip), |x, y| {
                        mix(0, outer.coverage(x, y), u8::MAX - inner.coverage(x, y))
                    });
                }
            }
            Shape::Glyphs { origin, glyphs } => {
                for glyph in glyphs {
                    self.glyph(*glyph, *origin, &ink, type_setter, scale, clip);
                }
            }
            Shape::Path(path) => {
                let filled = path.rasterize_within(path.bounds().intersect(clip));
                self.cover(&ink, filled.bounds, |x, y| filled.at(x, y));
            }
            Shape::Shadow { corner, blur } => {
                let area = mark.area.shrink(*blur);
                self.cover(&ink, clip, |x, y| shade(area, *corner, *blur, x, y));
            }
            Shape::Frost { corner, blur } => {
                let outer = RoundedRect::new(mark.area, *corner);
                self.frost(clip, to_f32(*blur), |x, y| {
                    let share = mix(0, outer.coverage(x, y), ink.color.alpha);
                    ink.at(x, y, share).1
                });
            }
            Shape::Open { .. } | Shape::Cut | Shape::Close(_) => {}
        }
    }

    fn frost(&mut self, clip: PixelRect, blur: f32, coverage: impl Fn(i32, i32) -> u8) {
        let area = clip.shrink(-blur_reach(blur)).intersect(self.size);
        let mut behind = Self::pane(area);
        behind.lay(self, area, u8::MAX, Blending::Normal);
        behind.soften(blur, true);
        for y in clip.top..clip.bottom {
            for x in clip.left..clip.right {
                let soft = behind.pixel(x, y).to_be_bytes();
                let share = coverage(x, y);
                if let Some(pixel) = self.pixel_mut(x, y) {
                    let mut parts = pixel.to_be_bytes();
                    for (part, soft) in parts.iter_mut().zip(soft) {
                        *part = mix(*part, soft, share);
                    }
                    *pixel = u32::from_be_bytes(parts);
                }
            }
        }
    }

    fn position(&self, x: i32, y: i32) -> usize {
        index(y - self.size.top) * index(self.size.width()) + index(x - self.size.left)
    }

    pub fn pixel(&self, x: i32, y: i32) -> u32 {
        self.pixels.get(self.position(x, y)).copied().unwrap_or(0)
    }

    pub fn pixel_mut(&mut self, x: i32, y: i32) -> Option<&mut u32> {
        let position = self.position(x, y);
        self.pixels.get_mut(position)
    }

    fn glyph(
        &mut self,
        glyph: Glyph,
        origin: Point,
        ink: &Ink<'_>,
        type_setter: &mut Typesetter,
        scale: f32,
        clip: PixelRect,
    ) {
        let Some(mask) = type_setter.mask(glyph.key) else {
            return;
        };
        let left = round((origin.x + glyph.origin.x) * scale);
        let top = round((origin.y + glyph.origin.y) * scale);
        let visible = mask.bounds.translate(left, top).intersect(clip);
        self.cover(ink, visible, |x, y| mask.at(x - left, y - top));
    }

    fn fill(&mut self, ink: &Ink<'_>, clip: PixelRect, shape: &RoundedRect) {
        for top in clip.top..clip.bottom {
            let row = PixelRect {
                top,
                bottom: top + 1,
                ..clip
            };
            let full = shape.full_part(row);
            let full = ink.clip.map_or(full, |clip| clip.full_part(full));
            let Some(color) = ink.color_of_row(row).filter(|_| !full.is_empty()) else {
                self.cover(ink, row, |x, y| shape.coverage(x, y));
                continue;
            };
            let before = PixelRect {
                right: full.left,
                ..row
            };
            let after = PixelRect {
                left: full.right,
                ..row
            };
            self.cover(ink, before, |x, y| shape.coverage(x, y));
            self.flood(full, color);
            self.cover(ink, after, |x, y| shape.coverage(x, y));
        }
    }

    fn flood(&mut self, row: PixelRect, color: Rgba) {
        let start = self.position(row.left, row.top);
        let end = start + index(row.width());
        let Some(pixels) = self.pixels.get_mut(start..end) else {
            return;
        };
        if color.alpha == u8::MAX {
            pixels.fill(u32::from_be_bytes([
                u8::MAX,
                color.red,
                color.green,
                color.blue,
            ]));
        } else if color.alpha > 0 {
            for pixel in pixels {
                *pixel = blended(*pixel, color, color.alpha);
            }
        }
    }

    fn cover(&mut self, ink: &Ink<'_>, clip: PixelRect, coverage: impl Fn(i32, i32) -> u8) {
        for y in clip.top..clip.bottom {
            for x in clip.left..clip.right {
                let coverage = coverage(x, y);
                if coverage > 0 {
                    let (color, coverage) = ink.at(x, y, coverage);
                    self.blend(x, y, color, coverage);
                }
            }
        }
    }

    fn blend(&mut self, x: i32, y: i32, color: Rgba, coverage: u8) {
        let amount = mix(0, color.alpha, coverage);
        if amount == 0 {
            return;
        }
        if let Some(pixel) = self.pixel_mut(x, y) {
            *pixel = blended(*pixel, color, amount);
        }
    }
}

const fn blended(pixel: u32, color: Rgba, amount: u8) -> u32 {
    let [alpha, red, green, blue] = pixel.to_be_bytes();
    u32::from_be_bytes([
        mix(alpha, u8::MAX, amount),
        mix(red, color.red, amount),
        mix(green, color.green, amount),
        mix(blue, color.blue, amount),
    ])
}

fn sides(area: PixelRect, depth: i32) -> [PixelRect; 4] {
    let top = (area.top + depth).min(area.bottom);
    let bottom = (area.bottom - depth).max(top);
    let left = (area.left + depth).min(area.right);
    let right = (area.right - depth).max(left);
    let middle = PixelRect {
        top,
        bottom,
        ..area
    };
    [
        PixelRect {
            bottom: top,
            ..area
        },
        PixelRect {
            right: left,
            ..middle
        },
        PixelRect {
            left: right,
            ..middle
        },
        PixelRect {
            top: bottom,
            ..area
        },
    ]
}

impl Pane {
    fn finished(mut self, finish: &Finish) -> Canvas {
        self.canvas.soften(finish.effects.blur, false);
        self.canvas.recolor(&finish.effects);
        if let Some(mask) = &self.mask {
            self.canvas.keep_within(mask);
        }
        self.canvas
    }
}

impl Ink<'_> {
    fn color_of_row(&self, row: PixelRect) -> Option<Rgba> {
        self.pattern.map_or(Some(self.color), |pattern| {
            pattern
                .is_level()
                .then(|| pattern.at(row.left, row.top).faded(self.color.alpha))
        })
    }

    fn at(&self, x: i32, y: i32, coverage: u8) -> (Rgba, u8) {
        let color = self.pattern.map_or(self.color, |pattern| {
            pattern.at(x, y).faded(self.color.alpha)
        });
        let clip = self.clip.map_or(u8::MAX, |clip| clip.coverage(x, y));
        (color, mix(0, coverage, clip))
    }
}

fn shade(area: PixelRect, corner: i32, blur: i32, x: i32, y: i32) -> u8 {
    let most = area.width().min(area.height()) / 2;
    let corner = (corner + blur / 2).min(most);
    let outside =
        |at: i32, low: i32, high: i32| to_f32((low + corner - at).max(at - (high - 1 - corner)));
    let (across, down) = (
        outside(x, area.left, area.right),
        outside(y, area.top, area.bottom),
    );
    let beyond = Point {
        x: across.max(0.0),
        y: down.max(0.0),
    };
    let distance = square_root(beyond.x * beyond.x + beyond.y * beyond.y)
        + across.max(down).min(0.0)
        - to_f32(corner);
    let reach = to_f32(blur.max(1));
    let share = ((reach - distance) / (2.0 * reach)).clamp(0.0, 1.0);
    coverage(share * share * (3.0 - 2.0 * share))
}

impl RoundedRect {
    fn clipping(clip: Clip) -> Self {
        Self {
            is_sharp: clip.is_sharp,
            ..Self::new(clip.area, clip.corner)
        }
    }

    fn new(area: PixelRect, corner: i32) -> Self {
        let most = LARGEST_CORNER.min(area.width().min(area.height()) / 2);
        let corner = corner.clamp(0, most);
        let mask = Path::top_leading_corner(to_f32(corner)).rasterize(|point| point);
        Self {
            area,
            corner,
            mask,
            is_sharp: [false; 4],
        }
    }

    fn full_part(&self, row: PixelRect) -> PixelRect {
        let Self { area, corner, .. } = *self;
        let down = (row.top - area.top).min(area.bottom - 1 - row.top);
        let inset = if down < corner { corner } else { 0 };
        row.intersect(PixelRect {
            left: area.left + inset,
            right: area.right - inset,
            ..area
        })
    }

    fn coverage(&self, x: i32, y: i32) -> u8 {
        let across = (x - self.area.left).min(self.area.right - 1 - x);
        let down = (y - self.area.top).min(self.area.bottom - 1 - y);
        if across < 0 || down < 0 {
            0
        } else if across < self.corner && down < self.corner {
            let is_right = x - self.area.left > across;
            let place = match (y - self.area.top > down, is_right) {
                (false, is_right) => usize::from(is_right),
                (true, is_right) => 3 - usize::from(is_right),
            };
            if self.is_sharp[place] {
                return u8::MAX;
            }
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
