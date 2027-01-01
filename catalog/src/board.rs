use alloc::string::{String, ToString as _};
use alloc::vec::Vec;
use choscormobile_package::{Extent, Face, MOST_WIDGET_SET_BYTES, Widget};
use core::fmt::Write as _;

pub const MOST_PLACED: usize = 12;
const LONGEST_FIELD: usize = 255;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Known {
    app: u32,
    name: String,
    title: String,
    extents: Vec<Extent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Placed {
    number: u32,
    app: u32,
    name: String,
    extent: Extent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    known: Vec<Known>,
    placed: Vec<Placed>,
    next: u32,
}

impl Board {
    pub fn learn(&mut self, app: u32, widgets: &[Widget]) -> bool {
        let found: Vec<Known> = widgets
            .iter()
            .map(|widget| Known {
                app,
                name: widget.name.clone(),
                title: widget.title.clone(),
                extents: widget.faces.iter().map(|face| face.extent).collect(),
            })
            .collect();
        let has_changed = !self.known_of(app).eq(&found);
        if has_changed {
            self.known.retain(|known| known.app != app);
            self.known.extend(found);
            self.known.sort_by_key(|known| known.app);
        }
        has_changed
    }

    pub fn forget(&mut self, app: u32) -> bool {
        let before = (self.known.len(), self.placed.len());
        self.known.retain(|known| known.app != app);
        self.placed.retain(|placed| placed.app != app);
        before != (self.known.len(), self.placed.len())
    }

    pub fn place(&mut self, app: u32, index: usize, extent: Extent) -> bool {
        let known = self.known_of(app).nth(index);
        let Some(known) = known.filter(|known| known.extents.contains(&extent)) else {
            return false;
        };
        if self.placed.len() >= MOST_PLACED || self.next == u32::MAX {
            return false;
        }
        let name = known.name.clone();
        self.next += 1;
        self.placed.push(Placed {
            number: self.next,
            app,
            name,
            extent,
        });
        true
    }

    pub fn take_away(&mut self, number: u32) -> bool {
        let before = self.placed.len();
        self.placed.retain(|placed| placed.number != number);
        self.placed.len() < before
    }

    #[must_use]
    pub fn shows(&self, app: u32) -> bool {
        self.placed.iter().any(|placed| placed.app == app)
    }

    fn known_of(&self, app: u32) -> impl Iterator<Item = &Known> {
        self.known.iter().filter(move |known| known.app == app)
    }

    #[must_use]
    pub fn describe(&self) -> String {
        let mut text = String::new();
        for placed in &self.placed {
            let mut all = self.known_of(placed.app);
            let index = all.position(|known| known.name == placed.name);
            let index = index.map_or_else(String::new, |index| index.to_string());
            let extent = placed.extent.name();
            let _ = writeln!(
                text,
                "placed\t{}\t{}\t{index}\t{extent}",
                placed.number, placed.app
            );
        }
        let mut last = None;
        let mut index = 0;
        for known in &self.known {
            index = if last == Some(known.app) {
                index + 1
            } else {
                0
            };
            last = Some(known.app);
            let _ = write!(text, "known\t{}\t{index}\t{}\t", known.app, known.title);
            for (place, extent) in known.extents.iter().enumerate() {
                let comma = if place == 0 { "" } else { "," };
                let _ = write!(text, "{comma}{}", extent.name());
            }
            text.push('\n');
        }
        text
    }

    #[must_use]
    pub fn faces(&self, mut load: impl FnMut(u32) -> Option<Vec<Widget>>) -> Vec<u8> {
        let mut shown = Vec::new();
        let mut loaded: Option<(u32, Vec<Widget>)> = None;
        let mut in_order: Vec<&Placed> = self.placed.iter().collect();
        in_order.sort_by_key(|placed| placed.app);
        for placed in in_order {
            if loaded.as_ref().is_none_or(|(app, _)| *app != placed.app) {
                loaded = Some((placed.app, load(placed.app).unwrap_or_default()));
            }
            let widgets = loaded.iter().flat_map(|(_, widgets)| widgets);
            let Some((title, face)) = find(widgets, placed) else {
                continue;
            };
            let widget = Widget {
                name: placed.number.to_string(),
                title,
                about: String::new(),
                faces: Vec::from([face]),
            };
            let bytes = Widget::write_all(&[widget]);
            if shown.len() + bytes.len() <= MOST_WIDGET_SET_BYTES {
                shown.extend(bytes);
            }
        }
        shown
    }

    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let mut bytes = self.next.to_le_bytes().to_vec();
        for placed in &self.placed {
            bytes.extend(placed.number.to_le_bytes());
            bytes.extend(placed.app.to_le_bytes());
            bytes.push(placed.extent as u8);
            push(&mut bytes, &placed.name);
        }
        bytes.extend(0_u32.to_le_bytes());
        for known in &self.known {
            bytes.extend(known.app.to_le_bytes());
            bytes.push(
                known
                    .extents
                    .iter()
                    .fold(0, |all, extent| all | bit(*extent)),
            );
            push(&mut bytes, &known.name);
            push(&mut bytes, &known.title);
        }
        bytes
    }

    #[must_use]
    pub fn unpack(mut bytes: &[u8]) -> Option<Self> {
        let mut board = Self {
            next: take_number(&mut bytes)?,
            ..Self::default()
        };
        loop {
            let number = take_number(&mut bytes)?;
            if number == 0 {
                break;
            }
            let last = board.placed.last().map_or(0, |placed| placed.number);
            if number <= last || number > board.next || board.placed.len() >= MOST_PLACED {
                return None;
            }
            board.placed.push(Placed {
                number,
                app: take_number(&mut bytes)?,
                extent: extent_from(take_byte(&mut bytes)?)?,
                name: take_words(&mut bytes)?,
            });
        }
        while !bytes.is_empty() {
            let app = take_number(&mut bytes)?;
            let bits = take_byte(&mut bytes)?;
            let extents: Vec<Extent> = Extent::HOME
                .into_iter()
                .filter(|extent| bits & bit(*extent) != 0)
                .collect();
            let all = extents.iter().fold(0, |all, extent| all | bit(*extent));
            let is_in_order = board.known.last().is_none_or(|last| last.app <= app);
            if extents.is_empty() || all != bits || !is_in_order {
                return None;
            }
            board.known.push(Known {
                app,
                extents,
                name: take_words(&mut bytes)?,
                title: take_words(&mut bytes)?,
            });
        }
        Some(board)
    }
}

fn find<'a>(
    mut widgets: impl Iterator<Item = &'a Widget>,
    placed: &Placed,
) -> Option<(String, Face)> {
    let widget = widgets.find(|widget| widget.name == placed.name)?;
    let mut faces = widget.faces.iter();
    let face = faces.find(|face| face.extent == placed.extent)?;
    Some((widget.title.clone(), face.clone()))
}

const fn bit(extent: Extent) -> u8 {
    1 << extent as u8
}

fn extent_from(number: u8) -> Option<Extent> {
    Extent::HOME.get(usize::from(number)).copied()
}

fn push(bytes: &mut Vec<u8>, words: &str) {
    bytes.push(u8::try_from(words.len()).unwrap_or(u8::MAX));
    bytes.extend(words.bytes().take(LONGEST_FIELD));
}

fn take_number(bytes: &mut &[u8]) -> Option<u32> {
    let (number, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(u32::from_le_bytes(*number))
}

fn take_byte(bytes: &mut &[u8]) -> Option<u8> {
    let (byte, rest) = bytes.split_first()?;
    *bytes = rest;
    Some(*byte)
}

fn take_words(bytes: &mut &[u8]) -> Option<String> {
    let length = take_byte(bytes)?;
    let (words, rest) = bytes.split_at_checked(usize::from(length))?;
    *bytes = rest;
    let words = core::str::from_utf8(words).ok()?;
    (!words.contains(char::is_control)).then(|| words.into())
}
