use alloc::vec::Vec;

use choscormobile_ui::{Cap, Glyph, Join, Path, Rgba, Stroke};

use super::pen::{Area, Limit, Pen};
use super::{Painter, Rule, View};
use crate::css::kinds::DecorationStyle;
use crate::css::properties::Style;
use crate::fonts::Form;
use crate::layout::tree::{LayoutBox, Replaced};
use crate::layout::{Point, Words};

const GREY: Rgba = Rgba::from_hex(0xFF76_7676);
const WHITE: Rgba = Rgba::from_hex(0xFFFF_FFFF);
const BLUE: Rgba = Rgba::from_hex(0xFF00_75FF);
const RULE: f32 = 0.06;

fn lines(pen: &Pen, origin: Point, size: f32, points: &[&[Point]], width: f32) -> Path {
    let mut path = Path::default();
    for line in points {
        for (index, point) in line.iter().enumerate() {
            let dot = pen.dot((origin.0 + point.0 * size, origin.1 + point.1 * size));
            if index == 0 {
                path.move_to(dot);
            } else {
                path.line_to(dot);
            }
        }
    }
    if width <= 0.0 {
        path.close();
        return path;
    }
    path.stroke(&Stroke {
        width: width * size * pen.scale,
        cap: Cap::Round,
        join: Join::Round,
        miter: 1.0,
        dashes: Vec::new(),
        phase: 0.0,
    })
}

fn arrow(pen: &Pen, letter: char, at: Point, size: f32) -> Option<Path> {
    let top = (at.0, at.1 - size * 0.74);
    let draw = |points: &[&[Point]], width: f32| lines(pen, top, size, points, width);
    let thin = 0.07;
    Some(match letter {
        '✓' | '✔' | '☑' => draw(&[&[(0.08, 0.42), (0.24, 0.6), (0.54, 0.18)]], thin),
        '✕' | '✖' | '✗' | '✘' | '⨯' => draw(
            &[&[(0.1, 0.18), (0.5, 0.58)], &[(0.5, 0.18), (0.1, 0.58)]],
            thin,
        ),
        '→' | '⟶' | '➔' | '➜' => draw(
            &[
                &[(0.05, 0.4), (0.55, 0.4)],
                &[(0.38, 0.22), (0.56, 0.4), (0.38, 0.58)],
            ],
            thin,
        ),
        '←' | '⟵' => draw(
            &[
                &[(0.05, 0.4), (0.55, 0.4)],
                &[(0.22, 0.22), (0.04, 0.4), (0.22, 0.58)],
            ],
            thin,
        ),
        '↑' => draw(
            &[
                &[(0.3, 0.1), (0.3, 0.7)],
                &[(0.12, 0.28), (0.3, 0.1), (0.48, 0.28)],
            ],
            thin,
        ),
        '↓' => draw(
            &[
                &[(0.3, 0.1), (0.3, 0.7)],
                &[(0.12, 0.52), (0.3, 0.7), (0.48, 0.52)],
            ],
            thin,
        ),
        '▼' | '▾' | '⏷' => draw(&[&[(0.08, 0.25), (0.52, 0.25), (0.3, 0.6)]], 0.0),
        '▲' | '▴' | '⏶' => draw(&[&[(0.08, 0.6), (0.52, 0.6), (0.3, 0.25)]], 0.0),
        '►' | '▶' | '▸' => draw(&[&[(0.12, 0.18), (0.12, 0.62), (0.5, 0.4)]], 0.0),
        '◄' | '◀' | '◂' => draw(&[&[(0.5, 0.18), (0.5, 0.62), (0.12, 0.4)]], 0.0),
        _ => return None,
    })
}

fn sign(pen: &Pen, letter: char, at: Point, size: f32) -> Path {
    if let Some(path) = arrow(pen, letter, at, size) {
        return path;
    }
    let top = (at.0, at.1 - size * 0.74);
    let draw = |points: &[&[Point]], width: f32| lines(pen, top, size, points, width);
    match letter {
        '■' | '▪' | '◼' => {
            let half = if letter == '▪' { 0.15 } else { 0.25 };
            let (near, far) = (0.3 - half, 0.3 + half);
            let (high, low) = (0.42 - half, 0.42 + half);
            draw(
                &[&[(near, high), (far, high), (far, low), (near, low)]],
                0.0,
            )
        }
        '□' | '☐' => draw(
            &[&[
                (0.08, 0.18),
                (0.52, 0.18),
                (0.52, 0.62),
                (0.08, 0.62),
                (0.08, 0.18),
            ]],
            0.05,
        ),
        '●' | '○' | '◦' | '⬤' => {
            let radius = if letter == '◦' { 0.14 } else { 0.24 };
            let area = Area {
                at: (
                    top.0 + (0.3 - radius) * size,
                    top.1 + (0.42 - radius) * size,
                ),
                size: (radius * 2.0 * size, radius * 2.0 * size),
            };
            let round = radius * size;
            let mut path = pen.rounded(&area, &[(round, round); 4]);
            if matches!(letter, '○' | '◦') {
                let inner = area.grown(-size * 0.05);
                let round = round - size * 0.05;
                path.append(
                    &pen.rounded(&inner, &[(round, round); 4]).reversed(),
                    |dot| dot,
                );
            }
            path
        }
        '★' | '☆' => draw(
            &[&[
                (0.3, 0.1),
                (0.37, 0.32),
                (0.6, 0.32),
                (0.41, 0.46),
                (0.48, 0.68),
                (0.3, 0.54),
                (0.12, 0.68),
                (0.19, 0.46),
                (0.0, 0.32),
                (0.23, 0.32),
            ]],
            0.0,
        ),
        _ => draw(
            &[&[
                (0.08, 0.06),
                (0.5, 0.06),
                (0.5, 0.74),
                (0.08, 0.74),
                (0.08, 0.06),
            ]],
            0.04,
        ),
    }
}

impl Painter<'_> {
    pub(super) fn letters(&mut self, words: &Words, at: Point, color: Rgba, limit: Limit) {
        let mut glyphs: Vec<Glyph> = Vec::new();
        let mut x = at.0;
        let size = words.choice.size;
        for letter in &words.letters {
            match letter.form {
                Form::Glyph(mut glyph) => {
                    glyph.origin.x += x + letter.nudge;
                    glyph.origin.y += at.1;
                    glyphs.push(glyph);
                }
                Form::Sign(shown) if !shown.is_whitespace() => {
                    let path = sign(&self.pen, shown, (x, at.1), size);
                    self.pen.path(path, color, limit);
                }
                _ => {}
            }
            x += letter.advance;
        }
        if glyphs.is_empty() {
            return;
        }
        let area = Area {
            at: (at.0, at.1 - size),
            size: (x - at.0, size * 1.5),
        };
        self.pen.letters(glyphs, &area, color, limit);
    }

    pub(super) fn rule(
        &mut self,
        rule: &Rule,
        area: &Area,
        baseline: f32,
        words: &Words,
        view: &View,
        is_over: bool,
    ) {
        let least = 1.0 / self.pen.scale;
        let thick = rule.thickness.unwrap_or(rule.size * RULE).max(least);
        let size = words.choice.size;
        let mut places = Vec::new();
        if is_over {
            if rule.which.through {
                places.push(baseline - size * 0.28 - thick / 2.0);
            }
        } else {
            if rule.which.under {
                places.push(baseline + rule.offset.unwrap_or(size * 0.1));
            }
            if rule.which.over {
                places.push(baseline - words.choice.ascent);
            }
        }
        for y in places {
            let at = (area.at.0, y);
            let width = area.size.0;
            let mut line = |y: f32| {
                let line = Area {
                    at: (at.0, y),
                    size: (width, thick),
                };
                self.pen.fill(&line, rule.color, view.limit);
            };
            match rule.style {
                DecorationStyle::Solid => line(y),
                DecorationStyle::Double => {
                    line(y);
                    line(y + thick * 2.0);
                }
                DecorationStyle::Dotted | DecorationStyle::Dashed => {
                    let is_dotted = rule.style == DecorationStyle::Dotted;
                    self.dashed(at, width, thick, true, is_dotted, rule.color, view.limit);
                }
                DecorationStyle::Wavy => self.wave(at, width, thick, rule.color, view.limit),
            }
        }
    }

    fn wave(&mut self, at: Point, width: f32, thick: f32, color: Rgba, limit: Limit) {
        let step = (thick * 2.0).max(1.0);
        let mut points = Vec::new();
        let mut x = 0.0;
        let mut is_low = false;
        while x <= width && points.len() < 4000 {
            points.push((at.0 + x, at.1 + if is_low { step } else { 0.0 }));
            x += step;
            is_low = !is_low;
        }
        let path = lines(&self.pen, (0.0, 0.0), 1.0, &[&points], thick);
        self.pen.path(path, color, limit);
    }

    pub(super) fn control(
        &mut self,
        kind: &Replaced,
        style: &Style,
        area: &Area,
        found: &LayoutBox,
        view: &View,
    ) {
        let accent = style.text.accent.unwrap_or(BLUE);
        let (width, height) = area.size;
        let share = found.natural.ratio.unwrap_or(0.0).clamp(0.0, 1.0);
        let is_on = share > 0.5;
        match kind {
            Replaced::Check | Replaced::Radio => {
                let side = width.min(height);
                let round = if *kind == Replaced::Radio {
                    side / 2.0
                } else {
                    side * 0.18
                };
                let corners = [(round, round); 4];
                self.flood(
                    area,
                    &corners,
                    if is_on { accent } else { GREY },
                    view.limit,
                );
                if !is_on {
                    let inner = (round - 1.0).max(0.0);
                    self.flood(&area.grown(-1.0), &[(inner, inner); 4], WHITE, view.limit);
                } else if *kind == Replaced::Radio {
                    let dot = area.grown(-side * 0.3);
                    let round = side * 0.2;
                    self.flood(&dot, &[(round, round); 4], WHITE, view.limit);
                } else {
                    let tick: &[Point] = &[(0.22, 0.52), (0.42, 0.72), (0.78, 0.3)];
                    let path = lines(&self.pen, area.at, side, &[tick], 0.13);
                    self.pen.path(path, WHITE, view.limit);
                }
            }
            Replaced::Range | Replaced::Progress => {
                let thick = if *kind == Replaced::Range {
                    4.0
                } else {
                    height
                };
                let groove = Area {
                    at: (area.at.0, area.at.1 + (height - thick) / 2.0),
                    size: (width, thick),
                };
                let round = thick / 2.0;
                let corners = [(round, round); 4];
                self.flood(&groove, &corners, Rgba::from_hex(0xFFE0_E0E0), view.limit);
                let done = Area {
                    size: (width * share, thick),
                    ..groove
                };
                self.flood(&done, &corners, accent, view.limit);
                if *kind == Replaced::Range {
                    let side = height.min(16.0);
                    let knob = Area {
                        at: (
                            area.at.0 + (width - side) * share,
                            area.at.1 + (height - side) / 2.0,
                        ),
                        size: (side, side),
                    };
                    self.flood(&knob, &[(side / 2.0, side / 2.0); 4], accent, view.limit);
                }
            }
            Replaced::Picture(_) | Replaced::Drawing(_) | Replaced::Blank => {}
        }
    }
}
