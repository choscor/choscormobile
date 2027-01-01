use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::font::{Face, GlyphId};
use crate::geometry::{Point, Size};
use crate::num::{count_to_f32, round};
use crate::path::Mask;
use crate::view::Font;

const REGULAR: &[u8] = include_bytes!("../fonts/BeVietnamPro-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../fonts/BeVietnamPro-SemiBold.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Regular,
    Semibold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GlyphKey {
    weight: Weight,
    pixels_per_em: i32,
    glyph: GlyphId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub key: GlyphKey,
    pub origin: Point,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBlock {
    pub size: Size,
    pub glyphs: Vec<Glyph>,
}

pub struct Typesetter {
    regular: Option<Face<'static>>,
    semibold: Option<Face<'static>>,
    scale: f32,
    masks: BTreeMap<GlyphKey, Mask>,
}

struct Line {
    glyphs: Vec<(GlyphId, f32)>,
    width: f32,
}

impl Font {
    const fn points(self) -> f32 {
        match self {
            Self::LargeTitle => 34.0,
            Self::Title => 28.0,
            Self::Heading => 20.0,
            Self::Body => 17.0,
            Self::Callout => 16.0,
            Self::Footnote => 13.0,
            Self::Caption => 12.0,
        }
    }

    const fn weight(self) -> Weight {
        match self {
            Self::LargeTitle | Self::Title | Self::Heading => Weight::Semibold,
            Self::Body | Self::Callout | Self::Footnote | Self::Caption => Weight::Regular,
        }
    }
}

impl Typesetter {
    pub fn new(scale: f32) -> Self {
        Self {
            regular: Face::parse(REGULAR),
            semibold: Face::parse(SEMIBOLD),
            scale,
            masks: BTreeMap::new(),
        }
    }

    pub fn set(&self, text: &str, font: Font, width: f32, leading_share: f32) -> TextBlock {
        let Some(face) = self.face(font.weight()) else {
            return TextBlock::default();
        };
        let points = font.points();
        let lines = break_lines(face, text, points, width);
        let line_height = (face.ascent + face.descent) * points;
        let block_width = lines
            .iter()
            .fold(0.0_f32, |widest, line| widest.max(line.width));
        let pixels_per_em = round(points * self.scale);

        let mut glyphs = Vec::new();
        for (number, line) in lines.iter().enumerate() {
            let baseline = count_to_f32(number) * line_height + face.ascent * points;
            let start = (block_width - line.width) * leading_share;
            glyphs.extend(line.glyphs.iter().map(|&(glyph, x)| Glyph {
                key: GlyphKey {
                    weight: font.weight(),
                    pixels_per_em,
                    glyph,
                },
                origin: Point {
                    x: start + x,
                    y: baseline,
                },
            }));
        }
        TextBlock {
            size: Size {
                width: block_width,
                height: line_height * count_to_f32(lines.len()),
            },
            glyphs,
        }
    }

    pub fn mask(&mut self, key: GlyphKey) -> Option<&Mask> {
        if !self.masks.contains_key(&key) {
            let size = crate::num::to_f32(key.pixels_per_em);
            let mask = self
                .face(key.weight)?
                .outline(key.glyph)
                .rasterize(|point| Point {
                    x: point.x * size,
                    y: point.y * size,
                });
            self.masks.insert(key, mask);
        }
        self.masks.get(&key)
    }

    const fn face(&self, weight: Weight) -> Option<&Face<'static>> {
        match weight {
            Weight::Regular => self.regular.as_ref(),
            Weight::Semibold => self.semibold.as_ref(),
        }
    }
}

fn break_lines(face: &Face<'_>, text: &str, points: f32, limit: f32) -> Vec<Line> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = Line {
            glyphs: Vec::new(),
            width: 0.0,
        };
        let mut pen = 0.0_f32;
        for word in paragraph.split_inclusive(' ') {
            let visible = word.trim_end_matches(' ');
            let width: f32 = visible
                .chars()
                .map(|letter| face.advance(face.glyph(letter)) * points)
                .sum();
            if pen + width > limit && !line.glyphs.is_empty() {
                lines.push(core::mem::replace(
                    &mut line,
                    Line {
                        glyphs: Vec::new(),
                        width: 0.0,
                    },
                ));
                pen = 0.0;
            }
            for letter in word.chars() {
                let glyph = face.glyph(letter);
                let advance = face.advance(glyph) * points;
                if letter == ' ' {
                    pen += advance;
                    continue;
                }
                if pen + advance > limit && !line.glyphs.is_empty() {
                    lines.push(core::mem::replace(
                        &mut line,
                        Line {
                            glyphs: Vec::new(),
                            width: 0.0,
                        },
                    ));
                    pen = 0.0;
                }
                line.glyphs.push((glyph, pen));
                pen += advance;
                line.width = pen;
            }
        }
        lines.push(line);
    }
    lines
}
