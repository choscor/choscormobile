use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::font::{Face, GlyphId};
use crate::geometry::{Point, Size};
use crate::icon::Icon;
use crate::num::{count_to_f32, index, round, to_f32};
use crate::path::{Mask, Path};
use crate::view::Weight;

const REGULAR: &[u8] = include_bytes!("../fonts/BeVietnamPro-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../fonts/BeVietnamPro-SemiBold.ttf");
const ELLIPSIS: char = '…';
const MOST_MASKS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Outline {
    Letter(Weight, GlyphId),
    Icon(Icon),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GlyphKey {
    outline: Outline,
    pixels_per_em: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub key: GlyphKey,
    pub origin: Point,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    pub points: f32,
    pub weight: Weight,
    pub leading_share: f32,
    pub line_limit: Option<u32>,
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

#[derive(Default)]
struct Line {
    start: usize,
    end: usize,
    glyphs: Vec<(GlyphId, f32)>,
    width: f32,
}

struct Setting<'a> {
    face: &'a Face<'static>,
    lines: Vec<Line>,
    line_height: f32,
    width: f32,
    style: Typography,
}

impl TextBlock {
    pub fn zoomed(mut self, zoom: f32) -> Self {
        for glyph in &mut self.glyphs {
            glyph.origin = Point {
                x: glyph.origin.x * zoom,
                y: glyph.origin.y * zoom,
            };
            glyph.key.pixels_per_em = round(to_f32(glyph.key.pixels_per_em) * zoom);
        }
        self
    }
}

impl TextBlock {
    pub fn is_small(&self, pixels_per_em: f32) -> bool {
        self.glyphs
            .iter()
            .all(|glyph| to_f32(glyph.key.pixels_per_em) <= pixels_per_em)
    }
}

impl Typesetter {
    pub fn path(&self, block: &TextBlock, place: impl Fn(Point) -> Point) -> Path {
        let mut path = Path::default();
        for glyph in &block.glyphs {
            let size = to_f32(glyph.key.pixels_per_em);
            if let Some(outline) = self.outline(glyph.key) {
                path.append(&outline, |point| {
                    place(Point {
                        x: glyph.origin.x * self.scale + point.x * size,
                        y: glyph.origin.y * self.scale + point.y * size,
                    })
                });
            }
        }
        path
    }

    fn outline(&self, key: GlyphKey) -> Option<Path> {
        Some(match key.outline {
            Outline::Letter(weight, glyph) => self.face(weight)?.outline(glyph),
            Outline::Icon(icon) => icon.outline(),
        })
    }

    pub fn new(scale: f32) -> Self {
        Self {
            regular: Face::parse(REGULAR),
            semibold: Face::parse(SEMIBOLD),
            scale,
            masks: BTreeMap::new(),
        }
    }

    pub fn measure(&self, text: &str, style: Typography, width: f32) -> Size {
        self.arrange(text, style, width)
            .map_or_else(Size::default, |setting| setting.size())
    }

    pub fn set(&self, text: &str, style: Typography, width: f32) -> TextBlock {
        let Some(setting) = self.arrange(text, style, width) else {
            return TextBlock::default();
        };
        let pixels_per_em = round(style.points * self.scale);
        let mut glyphs = Vec::new();
        for (number, line) in setting.lines.iter().enumerate() {
            let y = count_to_f32(number) * setting.line_height + setting.face.ascent * style.points;
            let start = setting.line_start(line);
            glyphs.extend(line.glyphs.iter().map(|&(glyph, x)| Glyph {
                key: GlyphKey {
                    outline: Outline::Letter(style.weight, glyph),
                    pixels_per_em,
                },
                origin: Point { x: start + x, y },
            }));
        }
        TextBlock {
            size: setting.size(),
            glyphs,
        }
    }

    pub fn caret(&self, text: &str, style: Typography, width: f32, place: usize) -> Point {
        let Some(setting) = self.arrange(text, style, width) else {
            return Point::default();
        };
        let number = setting
            .lines
            .iter()
            .rposition(|line| line.start <= place)
            .unwrap_or(0);
        let Some(line) = setting.lines.get(number) else {
            return Point::default();
        };
        let before = text
            .get(line.start..place.min(line.end))
            .unwrap_or_default();
        let x: f32 = before.chars().map(|letter| setting.advance(letter)).sum();
        Point {
            x: (setting.line_start(line) + x).min(width),
            y: count_to_f32(number) * setting.line_height,
        }
    }

    pub fn place_at(&self, text: &str, style: Typography, width: f32, point: Point) -> usize {
        let Some(setting) = self.arrange(text, style, width) else {
            return 0;
        };
        let last = setting.lines.len().saturating_sub(1);
        let number = index(crate::num::floor(point.y / setting.line_height)).min(last);
        let Some(line) = setting.lines.get(number) else {
            return 0;
        };
        let mut pen = setting.line_start(line);
        for (offset, letter) in text
            .get(line.start..line.end)
            .unwrap_or_default()
            .char_indices()
        {
            let advance = setting.advance(letter);
            if point.x < pen + advance * 0.5 {
                return line.start + offset;
            }
            pen += advance;
        }
        line.end
    }

    pub fn line_height(&self, style: Typography) -> f32 {
        self.face(style.weight).map_or(style.points, |face| {
            (face.ascent + face.descent) * style.points
        })
    }

    pub fn icon(&self, icon: Icon, points: f32) -> Glyph {
        let pixels_per_em = round(points * self.scale);
        Glyph {
            key: GlyphKey {
                outline: Outline::Icon(icon),
                pixels_per_em,
            },
            origin: Point::default(),
        }
    }

    pub fn mask(&mut self, key: GlyphKey) -> Option<&Mask> {
        if !self.masks.contains_key(&key) {
            if self.masks.len() >= MOST_MASKS {
                self.masks.clear();
            }
            let size = to_f32(key.pixels_per_em);
            let outline = self.outline(key)?;
            let mask = outline.rasterize(|point| Point {
                x: point.x * size,
                y: point.y * size,
            });
            self.masks.insert(key, mask);
        }
        self.masks.get(&key)
    }

    fn arrange(&self, text: &str, style: Typography, width: f32) -> Option<Setting<'_>> {
        let face = self.face(style.weight)?;
        let mut setting = Setting {
            face,
            lines: Vec::new(),
            line_height: (face.ascent + face.descent) * style.points,
            width: 0.0,
            style,
        };
        setting.break_lines(text, width);
        setting.limit_lines(width);
        setting.width = setting
            .lines
            .iter()
            .fold(0.0, |widest, line| line.width.max(widest));
        Some(setting)
    }

    const fn face(&self, weight: Weight) -> Option<&Face<'static>> {
        match weight {
            Weight::Regular => self.regular.as_ref(),
            Weight::Semibold => self.semibold.as_ref(),
        }
    }
}

impl Setting<'_> {
    fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.line_height * count_to_f32(self.lines.len()),
        }
    }

    fn line_start(&self, line: &Line) -> f32 {
        (self.width - line.width) * self.style.leading_share
    }

    fn advance(&self, letter: char) -> f32 {
        self.face.advance(self.face.glyph(letter)) * self.style.points
    }

    fn break_lines(&mut self, text: &str, limit: f32) {
        let mut at = 0;
        for paragraph in text.split('\n') {
            let mut line = Line {
                start: at,
                end: at,
                ..Line::default()
            };
            let mut pen = 0.0_f32;
            for word in paragraph.split_inclusive(' ') {
                let visible = word.trim_end_matches(' ');
                let width: f32 = visible.chars().map(|letter| self.advance(letter)).sum();
                if pen + width > limit && !line.glyphs.is_empty() {
                    self.lines.push(core::mem::take(&mut line));
                    line.start = at;
                    pen = 0.0;
                }
                for letter in word.chars() {
                    let glyph = self.face.glyph(letter);
                    let advance = self.face.advance(glyph) * self.style.points;
                    if letter != ' ' {
                        if pen + advance > limit && !line.glyphs.is_empty() {
                            self.lines.push(core::mem::take(&mut line));
                            line.start = at;
                            pen = 0.0;
                        }
                        line.glyphs.push((glyph, pen));
                        line.width = pen + advance;
                    }
                    pen += advance;
                    at += letter.len_utf8();
                    line.end = at;
                }
            }
            line.end = at;
            self.lines.push(line);
            at += 1;
        }
    }

    fn limit_lines(&mut self, limit: f32) {
        let most = self
            .style
            .line_limit
            .and_then(|most| usize::try_from(most).ok());
        let Some(most) = most.filter(|&most| most > 0 && most < self.lines.len()) else {
            return;
        };
        self.lines.truncate(most);
        let ellipsis = self.face.glyph(ELLIPSIS);
        let extra = self.face.advance(ellipsis) * self.style.points;
        if let Some(line) = self.lines.last_mut() {
            while line.width + extra > limit {
                let Some((_, x)) = line.glyphs.pop() else {
                    break;
                };
                line.width = x;
            }
            line.glyphs.push((ellipsis, line.width));
            line.width += extra;
        }
    }
}
