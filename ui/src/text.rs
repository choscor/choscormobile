use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::font::{Face, GlyphId};
use crate::geometry::{PixelRect, Point, Rect, Size};
use crate::icon::Icon;
use crate::num::{count_to_f32, index, round, to_f32};
use crate::path::{Mask, Path};
use crate::view::{Cut, Hand, Weight};

const REGULAR: &[u8] = include_bytes!("../fonts/BeVietnamPro-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../fonts/BeVietnamPro-SemiBold.ttf");
const ELLIPSIS: char = '…';
const SLANT: f32 = 0.2;
const MOST_MASKS: usize = 4096;
const MOST_MASK_BYTES: usize = 16 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lettering {
    Ours(Hand),
    Added { face: u16, is_slanted: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Outline {
    Letter(Lettering, GlyphId),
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

impl Glyph {
    #[must_use]
    pub fn zoomed(&self, zoom: f32) -> Self {
        Self {
            key: GlyphKey {
                pixels_per_em: round(to_f32(self.key.pixels_per_em) * zoom),
                ..self.key
            },
            origin: Point {
                x: self.origin.x * zoom,
                y: self.origin.y * zoom,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    pub points: f32,
    pub hand: Hand,
    pub leading_share: f32,
    pub line_limit: Option<u32>,
    pub line_gap: f32,
    pub letter_gap: f32,
    pub cut: Cut,
    pub even_digits: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Words<'a> {
    pub text: &'a str,
    pub hands: &'a [(usize, Hand)],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBlock {
    pub size: Size,
    pub glyphs: Vec<Glyph>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub at: usize,
    pub line: usize,
    pub from: f32,
    pub to: f32,
}

pub struct Typesetter {
    regular: Option<Face<'static>>,
    semibold: Option<Face<'static>>,
    added: Vec<Vec<u8>>,
    scale: f32,
    masks: BTreeMap<GlyphKey, Mask>,
    mask_bytes: usize,
}

#[derive(Default)]
struct Line {
    start: usize,
    end: usize,
    letters: Vec<Letter>,
    width: f32,
}

#[derive(Clone, Copy)]
struct Letter {
    glyph: GlyphId,
    hand: Hand,
    at: usize,
    x: f32,
    advance: f32,
    nudge: f32,
    is_space: bool,
}

struct Setting<'a> {
    faces: &'a Typesetter,
    face: &'a Face<'static>,
    words: Words<'a>,
    lines: Vec<Line>,
    line_height: f32,
    digit: f32,
    width: f32,
    is_cut: bool,
    style: Typography,
}

impl<'a> From<&'a str> for Words<'a> {
    fn from(text: &'a str) -> Self {
        Self { text, hands: &[] }
    }
}

impl Words<'_> {
    fn hand(&self, at: usize) -> Option<Hand> {
        let mut runs = self.hands.iter();
        runs.find(|(end, _)| at < *end).map(|(_, hand)| *hand)
    }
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
            self.trace(glyph, &mut path, &place);
        }
        path
    }

    pub fn trace(&self, glyph: &Glyph, path: &mut Path, place: impl Fn(Point) -> Point) {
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

    fn outline(&self, key: GlyphKey) -> Option<Path> {
        Some(match key.outline {
            Outline::Letter(lettering, glyph) => {
                let (outline, is_slanted) = match lettering {
                    Lettering::Ours(hand) => {
                        (self.face(hand.weight)?.outline(glyph), hand.is_slanted)
                    }
                    Lettering::Added { face, is_slanted } => {
                        (self.added_face(face)?.outline(glyph), is_slanted)
                    }
                };
                if is_slanted {
                    outline.map(|point| Point {
                        x: point.x - point.y * SLANT,
                        ..point
                    })
                } else {
                    outline
                }
            }
            Outline::Icon(icon) => icon.outline(),
        })
    }

    pub fn new(scale: f32) -> Self {
        Self {
            regular: Face::parse(REGULAR),
            semibold: Face::parse(SEMIBOLD),
            added: Vec::new(),
            scale,
            masks: BTreeMap::new(),
            mask_bytes: 0,
        }
    }

    pub fn add_face(&mut self, data: Vec<u8>) -> Option<u16> {
        Face::parse(&data)?;
        let place = u16::try_from(self.added.len()).ok()?;
        self.added.push(data);
        Some(place)
    }

    fn added_face(&self, face: u16) -> Option<Face<'_>> {
        Face::parse(self.added.get(usize::from(face))?)
    }

    pub fn rise(&self, lettering: Lettering) -> Option<(f32, f32)> {
        let of = |face: &Face<'_>| (face.ascent, face.descent);
        match lettering {
            Lettering::Ours(hand) => self.face(hand.weight).map(of),
            Lettering::Added { face, .. } => self.added_face(face).map(|face| of(&face)),
        }
    }

    pub fn letter(&self, lettering: Lettering, letter: char, points: f32) -> Option<(Glyph, f32)> {
        let of = |face: &Face<'_>| {
            let glyph = face.glyph(letter);
            (!glyph.is_missing()).then(|| (glyph, face.advance(glyph)))
        };
        let (glyph, advance) = match lettering {
            Lettering::Ours(hand) => of(self.face(hand.weight)?),
            Lettering::Added { face, .. } => of(&self.added_face(face)?),
        }?;
        let key = GlyphKey {
            outline: Outline::Letter(lettering, glyph),
            pixels_per_em: round(points * self.scale),
        };
        let origin = Point::default();
        Some((Glyph { key, origin }, advance * points))
    }

    pub fn measure(&self, words: Words<'_>, style: Typography, width: f32) -> Size {
        self.arrange(words, style, width)
            .map_or_else(Size::default, |setting| setting.size())
    }

    pub fn is_cut(&self, words: Words<'_>, style: Typography, width: f32) -> bool {
        self.arrange(words, style, width)
            .is_some_and(|setting| setting.is_cut)
    }

    pub fn set(&self, words: Words<'_>, style: Typography, width: f32) -> (TextBlock, Vec<Span>) {
        let Some(setting) = self.arrange(words, style, width) else {
            return (TextBlock::default(), Vec::new());
        };
        let pixels_per_em = round(style.points * self.scale);
        let mut glyphs = Vec::new();
        let mut spans = Vec::new();
        for (number, line) in setting.lines.iter().enumerate() {
            let y = setting.line_top(number) + setting.face.ascent * style.points;
            let start = setting.line_start(line);
            for letter in line.letters.iter().filter(|letter| !letter.is_space) {
                let from = start + letter.x;
                glyphs.push(Glyph {
                    key: GlyphKey {
                        outline: Outline::Letter(Lettering::Ours(letter.hand), letter.glyph),
                        pixels_per_em,
                    },
                    origin: Point {
                        x: from + letter.nudge,
                        y,
                    },
                });
                spans.push(Span {
                    at: letter.at,
                    line: number,
                    from,
                    to: from + letter.advance,
                });
            }
        }
        let size = setting.size();
        (TextBlock { size, glyphs }, spans)
    }

    pub fn line_top(&self, style: Typography, line: usize) -> f32 {
        count_to_f32(line) * (self.line_height(style) + style.line_gap)
    }

    pub fn caret(&self, words: Words<'_>, style: Typography, width: f32, place: usize) -> Point {
        let Some(setting) = self.arrange(words, style, width) else {
            return Point::default();
        };
        let number = setting.line_of(place);
        let Some(line) = setting.lines.get(number) else {
            return Point::default();
        };
        Point {
            x: (setting.line_start(line) + line.reach(place)).min(width),
            y: setting.line_top(number),
        }
    }

    pub fn bands(
        &self,
        words: Words<'_>,
        style: Typography,
        width: f32,
        (from, to): (usize, usize),
    ) -> Vec<Rect> {
        let Some(setting) = self.arrange(words, style, width) else {
            return Vec::new();
        };
        let (first, last) = (setting.line_of(from), setting.line_of(to));
        let lines = setting.lines.iter().enumerate();
        lines
            .skip(first)
            .take(last + 1 - first)
            .map(|(number, line)| {
                let start = setting.line_start(line);
                let left = start + line.reach(from.max(line.start));
                let right = start + line.reach(to.min(line.end));
                let goes_on = number < last;
                let right = if goes_on {
                    right.max(left + 4.0)
                } else {
                    right
                };
                Rect {
                    origin: Point {
                        x: left,
                        y: setting.line_top(number),
                    },
                    size: Size {
                        width: (right.min(width) - left).max(0.0),
                        height: setting.line_height,
                    },
                }
            })
            .collect()
    }

    pub fn place_at(&self, words: Words<'_>, style: Typography, width: f32, point: Point) -> usize {
        let Some(setting) = self.arrange(words, style, width) else {
            return 0;
        };
        let last = setting.lines.len().saturating_sub(1);
        let number = index(crate::num::floor(
            point.y / (setting.line_height + style.line_gap),
        ))
        .min(last);
        let Some(line) = setting.lines.get(number) else {
            return 0;
        };
        let x = point.x - setting.line_start(line);
        let mut letters = line.letters.iter();
        letters
            .find(|letter| x < letter.x + letter.advance * 0.5)
            .map_or(line.end, |letter| letter.at)
    }

    pub fn line_height(&self, style: Typography) -> f32 {
        self.face(style.hand.weight).map_or(style.points, |face| {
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
            let size = to_f32(key.pixels_per_em);
            let outline = self.outline(key)?;
            let mask = outline.rasterize(|point| Point {
                x: point.x * size,
                y: point.y * size,
            });
            let added = mask.coverage.len();
            if self.masks.len() >= MOST_MASKS || self.mask_bytes + added > MOST_MASK_BYTES {
                self.masks.clear();
                self.mask_bytes = 0;
            }
            self.mask_bytes += added;
            self.masks.insert(key, mask);
        }
        self.masks.get(&key)
    }

    fn arrange<'a>(
        &'a self,
        words: Words<'a>,
        style: Typography,
        width: f32,
    ) -> Option<Setting<'a>> {
        let face = self.face(style.hand.weight)?;
        let digits = ('0'..='9').map(|digit| face.advance(face.glyph(digit)));
        let mut setting = Setting {
            faces: self,
            face,
            words,
            lines: Vec::new(),
            line_height: (face.ascent + face.descent) * style.points,
            digit: digits.fold(0.0, f32::max) * style.points,
            width: 0.0,
            is_cut: false,
            style,
        };
        setting.break_lines(width);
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

impl Line {
    fn reach(&self, place: usize) -> f32 {
        let next = self.letters.iter().find(|letter| letter.at >= place);
        let last = self.letters.last();
        next.map_or_else(
            || last.map_or(0.0, |letter| letter.x + letter.advance),
            |letter| letter.x,
        )
    }
}

impl Setting<'_> {
    fn line_of(&self, place: usize) -> usize {
        let mut lines = self.lines.iter();
        lines.rposition(|line| line.start <= place).unwrap_or(0)
    }

    fn size(&self) -> Size {
        let count = self.lines.len();
        Size {
            width: self.width,
            height: self.line_top(count.saturating_sub(1)) + self.line_height,
        }
    }

    fn line_top(&self, number: usize) -> f32 {
        count_to_f32(number) * (self.line_height + self.style.line_gap)
    }

    fn line_start(&self, line: &Line) -> f32 {
        (self.width - line.width) * self.style.leading_share
    }

    fn letter(&self, letter: char, at: usize) -> Letter {
        let hand = self.words.hand(at).unwrap_or(self.style.hand);
        let face = self.faces.face(hand.weight).unwrap_or(self.face);
        let glyph = face.glyph(letter);
        let natural = face.advance(glyph) * self.style.points;
        let width = if self.style.even_digits && letter.is_ascii_digit() {
            natural.max(self.digit)
        } else {
            natural
        };
        Letter {
            glyph,
            hand,
            at,
            x: 0.0,
            advance: (width + self.style.letter_gap).max(0.0),
            nudge: (width - natural) * 0.5,
            is_space: letter == ' ',
        }
    }

    fn break_lines(&mut self, limit: f32) {
        let mut at = 0;
        for paragraph in self.words.text.split('\n') {
            let mut line = Line {
                start: at,
                end: at,
                ..Line::default()
            };
            let mut pen = 0.0_f32;
            for word in paragraph.split_inclusive(' ') {
                let letters = word.trim_end_matches(' ');
                let width: f32 = letters
                    .char_indices()
                    .map(|(offset, letter)| self.letter(letter, at + offset).advance)
                    .sum();
                if pen + width > limit && line.width > 0.0 && !letters.is_empty() {
                    self.lines.push(core::mem::take(&mut line));
                    line.start = at;
                    pen = 0.0;
                }
                for letter in word.chars() {
                    let set = self.letter(letter, at);
                    if !set.is_space {
                        if pen + set.advance > limit && line.width > 0.0 {
                            self.lines.push(core::mem::take(&mut line));
                            line.start = at;
                            pen = 0.0;
                        }
                        line.width = pen + set.advance;
                    }
                    line.letters.push(Letter { x: pen, ..set });
                    pen += set.advance;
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
        self.is_cut = true;
        let start = self.lines.get(most - 1).map_or(0, |line| line.start);
        self.lines.truncate(most - 1);
        let rest = self.words.text.get(start..).unwrap_or_default();
        let letters: Vec<Letter> = rest
            .char_indices()
            .map(|(offset, letter)| {
                let letter = if letter == '\n' { ' ' } else { letter };
                self.letter(letter, start + offset)
            })
            .collect();
        let mark = self.letter(ELLIPSIS, start);
        let room = (limit - mark.advance).max(0.0);
        let share = match self.style.cut {
            Cut::End => 1.0,
            Cut::Middle => 0.5,
            Cut::Start => 0.0,
        };
        let front = fitting(letters.iter(), room * share);
        let used: f32 = letters
            .iter()
            .take(front)
            .map(|letter| letter.advance)
            .sum();
        let back = if share < 1.0 {
            let after = letters.iter().skip(front).rev();
            fitting(after, room - used)
        } else {
            0
        };
        let first = letters.iter().take(front);
        let ending = first.clone().rev().take_while(|letter| letter.is_space);
        let first = first.take(front - ending.count());
        let last = letters.iter().skip(letters.len() - back);
        let last = last.skip_while(|letter| letter.is_space);
        let mut line = Line {
            start,
            end: self.words.text.len(),
            ..Line::default()
        };
        let place = first.clone().next_back().map_or(start, |letter| letter.at);
        for letter in first.chain([&Letter { at: place, ..mark }]).chain(last) {
            line.letters.push(Letter {
                x: line.width,
                ..*letter
            });
            line.width += letter.advance;
        }
        self.lines.push(line);
    }
}

fn fitting<'a>(letters: impl Iterator<Item = &'a Letter>, room: f32) -> usize {
    let mut used = 0.0;
    letters
        .take_while(|letter| {
            used += letter.advance;
            used <= room
        })
        .count()
}

pub struct Dots {
    pub advance: f32,
    pub places: Vec<(i32, i32)>,
}

#[must_use]
pub fn dots_of(letter: char, pixels_per_em: f32, least_ink: u8) -> Option<Dots> {
    let face = Face::parse(SEMIBOLD)?;
    let glyph = face.glyph(letter);
    let mask = face.outline(glyph).rasterize(|point| Point {
        x: point.x * pixels_per_em,
        y: point.y * pixels_per_em,
    });
    let PixelRect {
        left,
        top,
        right,
        bottom,
    } = mask.bounds;
    let places = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
    Some(Dots {
        advance: face.advance(glyph) * pixels_per_em,
        places: places
            .zip(&mask.coverage)
            .filter(|(_, ink)| **ink >= least_ink)
            .map(|(place, _)| place)
            .collect(),
    })
}
