use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{
    Finish, Glyph, Mark, Matrix, Path, Pattern, Picture, PixelRect, Point as Dot, Rect, Rgba,
    SceneClip, Shape, Size,
};

use crate::layout::Point;

const FARTHEST: f64 = 1_000_000.0;
const LARGEST_LAYER: i32 = 4096;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub at: Point,
    pub size: (f32, f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limit {
    pub area: PixelRect,
    pub round: Option<SceneClip>,
}

pub type Corners = [(f32, f32); 4];

pub struct Pen {
    pub scale: f32,
    pub marks: Vec<Mark>,
}

impl Area {
    #[must_use]
    pub fn inset(&self, by: [f32; 4]) -> Self {
        Self {
            at: (self.at.0 + by[3], self.at.1 + by[0]),
            size: (
                (self.size.0 - by[1] - by[3]).max(0.0),
                (self.size.1 - by[0] - by[2]).max(0.0),
            ),
        }
    }

    #[must_use]
    pub fn grown(&self, by: f32) -> Self {
        Self {
            at: (self.at.0 - by, self.at.1 - by),
            size: (
                (self.size.0 + by * 2.0).max(0.0),
                (self.size.1 + by * 2.0).max(0.0),
            ),
        }
    }

    #[must_use]
    pub const fn moved(&self, by: Point) -> Self {
        Self {
            at: (self.at.0 + by.0, self.at.1 + by.1),
            size: self.size,
        }
    }
}

#[expect(clippy::cast_possible_truncation)]
pub fn whole(value: f32) -> i32 {
    math::round(f64::from(value).clamp(-FARTHEST, FARTHEST)) as i32
}

#[expect(clippy::cast_precision_loss)]
pub const fn to_f32(value: i32) -> f32 {
    value as f32
}

pub fn faded(color: Rgba, share: f32) -> Rgba {
    let alpha = whole(f32::from(color.alpha) * share.clamp(0.0, 1.0));
    Rgba {
        alpha: u8::try_from(alpha).unwrap_or(u8::MAX),
        ..color
    }
}

fn seen(back: &Matrix, area: PixelRect) -> Option<PixelRect> {
    let bounds = back.inverse()?.bounds(Rect {
        origin: Dot {
            x: to_f32(area.left),
            y: to_f32(area.top),
        },
        size: Size {
            width: to_f32(area.width()),
            height: to_f32(area.height()),
        },
    })?;
    Some(PixelRect {
        left: whole(bounds.origin.x),
        top: whole(bounds.origin.y),
        right: whole(bounds.origin.x + bounds.size.width),
        bottom: whole(bounds.origin.y + bounds.size.height),
    })
}

impl Pen {
    pub const fn new(scale: f32) -> Self {
        Self {
            scale,
            marks: Vec::new(),
        }
    }

    pub fn whole(&self, length: f32) -> i32 {
        whole(length * self.scale)
    }

    pub fn snap(&self, area: &Area) -> PixelRect {
        PixelRect {
            left: self.whole(area.at.0),
            top: self.whole(area.at.1),
            right: self.whole(area.at.0 + area.size.0),
            bottom: self.whole(area.at.1 + area.size.1),
        }
    }

    pub fn dot(&self, at: Point) -> Dot {
        Dot {
            x: at.0 * self.scale,
            y: at.1 * self.scale,
        }
    }

    pub fn rounded(&self, area: &Area, corners: &Corners) -> Path {
        let pixels = self.snap(area);
        let rect = Rect {
            origin: Dot {
                x: to_f32(pixels.left),
                y: to_f32(pixels.top),
            },
            size: Size {
                width: to_f32(pixels.width()),
                height: to_f32(pixels.height()),
            },
        };
        Path::with_corners(
            rect,
            corners.map(|(width, height)| Size {
                width: width * self.scale,
                height: height * self.scale,
            }),
        )
    }

    pub fn add(
        &mut self,
        shape: Shape,
        area: PixelRect,
        color: Rgba,
        pattern: Option<Pattern>,
        limit: Limit,
    ) {
        if color.alpha == 0 && pattern.is_none() {
            return;
        }
        let covered = match &shape {
            Shape::Path(path) => path.bounds().intersect(limit.area),
            _ => area.intersect(limit.area),
        };
        if covered.is_empty() {
            return;
        }
        self.marks.push(Mark {
            shape,
            area,
            visible: covered,
            color,
            pattern,
            clip: limit.round,
        });
    }

    pub fn fill(&mut self, area: &Area, color: Rgba, limit: Limit) {
        let area = self.snap(area);
        self.add(Shape::Fill { corner: 0 }, area, color, None, limit);
    }

    pub fn path(&mut self, path: Path, color: Rgba, limit: Limit) {
        self.add(Shape::Path(path), PixelRect::default(), color, None, limit);
    }

    pub fn letters(&mut self, glyphs: Vec<Glyph>, area: &Area, color: Rgba, limit: Limit) {
        let bounds = self.snap(&area.grown(area.size.1));
        let shape = Shape::Glyphs {
            origin: Dot::default(),
            glyphs,
        };
        self.add(shape, bounds, color, None, limit);
    }

    pub fn picture(&mut self, picture: Picture, area: &Area, limit: Limit) {
        let pixels = self.snap(area);
        let origin = Dot {
            x: to_f32(pixels.left),
            y: to_f32(pixels.top),
        };
        let across = Dot {
            x: to_f32(pixels.width()),
            y: 0.0,
        };
        let down = Dot {
            x: 0.0,
            y: to_f32(pixels.height()),
        };
        let pattern = Pattern::Picture(picture.sampler(origin, across, down));
        let color = Rgba::from_hex(0xFFFF_FFFF);
        self.add(
            Shape::Fill { corner: 0 },
            pixels,
            color,
            Some(pattern),
            limit,
        );
    }

    pub fn limited(&self, limit: Limit, area: &Area, corners: &Corners) -> Limit {
        let pixels = self.snap(area);
        let largest = corners
            .iter()
            .fold(0.0_f32, |most, corner| most.max(corner.0).max(corner.1));
        let round = if largest > 0.0 {
            Some(SceneClip {
                area: pixels,
                corner: self.whole(largest),
                is_sharp: corners.map(|corner| corner.0 <= 0.0),
            })
        } else {
            limit.round
        };
        Limit {
            area: limit.area.intersect(pixels),
            round,
        }
    }

    pub fn open(&mut self) -> usize {
        self.marks.push(Mark {
            shape: Shape::Open { reach: 0 },
            area: PixelRect::default(),
            visible: PixelRect::default(),
            color: Rgba::from_hex(0xFFFF_FFFF),
            pattern: None,
            clip: None,
        });
        self.marks.len() - 1
    }

    pub fn cut(&mut self) {
        self.marks.push(Mark {
            shape: Shape::Cut,
            area: PixelRect::default(),
            visible: PixelRect::default(),
            color: Rgba::from_hex(0xFFFF_FFFF),
            pattern: None,
            clip: None,
        });
    }

    fn inked(&self, start: usize) -> PixelRect {
        let mut depth = 0;
        let mut found = PixelRect::default();
        for mark in self.marks.iter().skip(start + 1) {
            match mark.shape {
                Shape::Open { .. } => depth += 1,
                Shape::Close(_) => {
                    depth -= 1;
                    if depth == 0 {
                        found = found.union(mark.visible);
                    }
                }
                Shape::Cut if depth == 0 => break,
                _ if depth == 0 => found = found.union(mark.visible),
                _ => {}
            }
        }
        found
    }

    pub fn close(&mut self, start: usize, finish: Finish, limit: Limit, opacity: f32) {
        let inked = self.inked(start);
        if inked.is_empty() || opacity <= 0.0 {
            self.marks.truncate(start);
            return;
        }
        let more = whole(finish.effects.blur * 3.0);
        let mut area = inked.shrink(-more);
        if finish.bend.is_none() {
            area = area.intersect(limit.area.shrink(-more));
        }
        area.right = area.right.min(area.left + LARGEST_LAYER);
        area.bottom = area.bottom.min(area.top + LARGEST_LAYER);
        if area.is_empty() {
            self.marks.truncate(start);
            return;
        }
        let visible = match &finish.bend {
            Some(bend) => {
                seen(bend, area).map_or(limit.area, |seen| seen.shrink(-1).intersect(limit.area))
            }
            None => area.intersect(limit.area),
        };
        if visible.is_empty() {
            self.marks.truncate(start);
            return;
        }
        let mark = &mut self.marks[start];
        mark.visible = visible;
        if finish.bend.is_some() {
            mark.area = area;
        } else {
            mark.shape = Shape::Open { reach: more };
            mark.visible = area;
        }
        self.marks.push(Mark {
            shape: Shape::Close(finish),
            area,
            visible,
            color: faded(Rgba::from_hex(0xFFFF_FFFF), opacity),
            pattern: None,
            clip: limit.round,
        });
    }
}
