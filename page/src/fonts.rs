use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use choscormobile_ui::{Glyph, Hand, Lettering, Typesetter, Weight};

use crate::css::kinds::FontStyle;
use crate::css::properties::Style;
use crate::css::sheet::Face;

const BOLD: f32 = 550.0;
const FIXED: f32 = 0.6;
const SIGN: f32 = 0.6;
const LARGEST: f32 = 1000.0;

struct Added {
    face: Face,
    place: u16,
}

pub struct Fonts {
    setter: Typesetter,
    added: Vec<Added>,
    advances: RefCell<BTreeMap<(Lettering, char), Option<f32>>>,
}

type Covered = (Lettering, Option<Rc<[(u32, u32)]>>);

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub size: f32,
    pub ascent: f32,
    pub descent: f32,
    is_fixed: bool,
    hands: Rc<[Covered]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Glyph(Glyph),
    Sign(char),
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    pub form: Form,
    pub advance: f32,
    pub nudge: f32,
}

impl Fonts {
    #[must_use]
    pub fn new(scale: f32) -> Self {
        Self {
            setter: Typesetter::new(scale),
            added: Vec::new(),
            advances: RefCell::default(),
        }
    }

    pub const fn setter(&mut self) -> &mut Typesetter {
        &mut self.setter
    }

    pub fn add(&mut self, face: Face, data: Vec<u8>) -> bool {
        let Some(place) = self.setter.add_face(data) else {
            return false;
        };
        self.added.push(Added { face, place });
        true
    }

    #[must_use]
    pub fn choose(&self, style: &Style) -> Choice {
        let text = &style.text;
        let is_slanted = text.font_style != FontStyle::Normal;
        let mut hands = Vec::new();
        let mut is_fixed = false;
        for (index, family) in text.font_family.iter().enumerate() {
            if index == 0 {
                is_fixed = is_monospace(family);
            }
            let mut found: Vec<&Added> = self
                .added
                .iter()
                .filter(|added| added.face.family.eq_ignore_ascii_case(family))
                .collect();
            if found.is_empty() {
                is_fixed |= hands.is_empty() && is_monospace(family);
                continue;
            }
            found.sort_by(|one, two| {
                let away = |added: &Added| {
                    let (least, most) = added.face.weight;
                    let off = (least - text.font_weight)
                        .max(text.font_weight - most)
                        .max(0.0);
                    off + if added.face.is_italic == is_slanted {
                        0.0
                    } else {
                        2000.0
                    }
                };
                away(one).total_cmp(&away(two))
            });
            for added in found {
                let lettering = Lettering::Added {
                    face: added.place,
                    is_slanted: is_slanted && !added.face.is_italic,
                };
                let ranges = &added.face.ranges;
                let ranges = (!ranges.is_empty()).then(|| Rc::from(ranges.as_slice()));
                hands.push((lettering, ranges));
            }
            is_fixed = false;
        }
        let weight = if text.font_weight >= BOLD {
            Weight::Semibold
        } else {
            Weight::Regular
        };
        let ours = Lettering::Ours(Hand { weight, is_slanted });
        hands.push((ours, None));
        let first = hands.first().map_or(ours, |(first, _)| *first);
        let (ascent, descent) = self.setter.rise(first).unwrap_or((1.0, 0.25));
        Choice {
            size: text.font_size,
            ascent: ascent * text.font_size,
            descent: descent * text.font_size,
            is_fixed,
            hands: hands.into(),
        }
    }

    #[must_use]
    pub fn letter(&self, choice: &Choice, letter: char) -> Letter {
        let size = choice.size;
        if is_hidden(letter) {
            return Letter {
                form: Form::None,
                advance: 0.0,
                nudge: 0.0,
            };
        }
        let shown = match letter {
            '\u{2011}' => '-',
            '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{3000}' | '\n' | '\t' => ' ',
            letter => letter,
        };
        let code = u32::from(shown);
        for (lettering, ranges) in choice.hands.iter() {
            let is_covered = ranges.as_ref().is_none_or(|ranges| {
                ranges
                    .iter()
                    .any(|(first, last)| (*first..=*last).contains(&code))
            });
            if !is_covered {
                continue;
            }
            let key = (*lettering, shown);
            let known = self.advances.borrow().get(&key).copied();
            if known == Some(None) {
                continue;
            }
            let found = self.setter.letter(*lettering, shown, size);
            if known.is_none() {
                let advance = found.map(|(_, advance)| advance);
                self.advances.borrow_mut().insert(key, advance);
            }
            let Some((glyph, natural)) = found else {
                continue;
            };
            let form = if shown == ' ' || shown == '\u{A0}' || size > LARGEST {
                Form::None
            } else {
                Form::Glyph(glyph)
            };
            let advance = if choice.is_fixed {
                FIXED * size
            } else {
                natural
            };
            return Letter {
                form,
                advance,
                nudge: (advance - natural) * 0.5,
            };
        }
        let is_wide = matches!(code, 0x1100..=0x115F | 0x2E80..=0xD7FF | 0xF900..=0xFAFF | 0xFE30..=0xFF60 | 0x1F000..=0x3_FFFF);
        Letter {
            form: Form::Sign(letter),
            advance: if is_wide { size } else { SIGN * size },
            nudge: 0.0,
        }
    }
}

fn is_monospace(family: &str) -> bool {
    [
        "monospace",
        "ui-monospace",
        "courier",
        "courier new",
        "consolas",
        "menlo",
        "monaco",
    ]
    .into_iter()
    .any(|known| family.eq_ignore_ascii_case(known))
}

const fn is_hidden(letter: char) -> bool {
    matches!(
        letter,
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}'
            | '\u{AD}' | '\u{FE00}'..='\u{FE0F}' | '\0'..='\u{8}' | '\u{300}'..='\u{36F}'
    )
}
