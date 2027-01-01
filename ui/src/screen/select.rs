use alloc::borrow::ToOwned as _;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Clip, Event, FIELD_MARGIN, Held, Screen};
use crate::color::Color;
use crate::geometry::{Insets, Point, Rect};
use crate::keyboard::Press as Stroke;
use crate::layout::{FIRST_GRIP, Focus};
use crate::scene::{Passage, Target};
use crate::view::{Align, Key, Kind, Shadow, Style, TouchUse, View};
use crate::wire::FIRST_SYSTEM_KEY;

const FIRST_COMMAND: u32 = FIRST_SYSTEM_KEY + 0x11_0010;
const MENU_HEIGHT: f32 = 44.0;
const MENU_MARGIN: f32 = 12.0;
const GRIP_LIFT: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Command {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

const COMMANDS: [(Command, &str); 4] = [
    (Command::Cut, "Cut"),
    (Command::Copy, "Copy"),
    (Command::Paste, "Paste"),
    (Command::SelectAll, "Select all"),
];

fn belongs_to_word(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, '_' | '\'' | '\u{300}'..='\u{36F}')
}

fn word_around(text: &str, place: usize) -> (usize, usize) {
    let place = text.floor_char_boundary(place);
    let (before, after) = text.split_at(place);
    let start = before.trim_end_matches(belongs_to_word).len();
    let rest = after.trim_start_matches(belongs_to_word).len();
    let end = text.len() - rest;
    if start < end {
        return (start, end);
    }
    let before = before.trim_end();
    let start = before.trim_end_matches(belongs_to_word).len();
    (start, before.len())
}

impl Held {
    const fn is_choosing(&self) -> bool {
        self.grip.is_some() || self.word.is_some()
    }
}

impl Screen {
    pub(super) const fn is_grip(key: Key) -> bool {
        key.0 == FIRST_GRIP || key.0 == FIRST_GRIP + 1
    }

    fn writing(&self, key: Key) -> Option<&Passage> {
        self.scene.writings.iter().find(|one| one.key == key)
    }

    pub(super) fn writing_under(&self, point: Point) -> Option<Key> {
        let writings = self.scene.writings.iter().rev();
        let mut found = writings.filter(|one| one.visible.contains(point));
        found.next().map(|one| one.key)
    }

    fn chosen(&self) -> Option<Focus> {
        self.picked.or(self.focus)
    }

    fn choose(&mut self, focus: Focus) {
        if self.focus.is_some_and(|now| now.key == focus.key) {
            self.focus = Some(focus);
        } else {
            self.picked = Some(focus);
        }
    }

    pub(super) fn choose_word(&mut self, key: Key, point: Point) -> Option<(usize, usize)> {
        let writing = self.writing(key)?;
        let place = writing.place_at(&self.type_setter, point);
        let (start, end) = if writing.is_secret {
            (0, writing.text.len())
        } else {
            word_around(&writing.text, place)
        };
        if writing.is_field && self.focus.is_none_or(|focus| focus.key != key) {
            let mut events = Vec::new();
            self.open_field(key, writing.raw_place(end), &mut events);
            self.waiting.extend(events);
        }
        let writing = self.writing(key)?;
        let focus = Focus {
            key,
            caret: writing.raw_place(end),
            anchor: writing.raw_place(start),
        };
        self.choose(focus);
        Some((focus.anchor, focus.caret))
    }

    pub(super) fn drag_choice(&mut self, held: &Held, point: Point) -> bool {
        let Some(now) = self.chosen().filter(|_| held.is_choosing()) else {
            return held.is_choosing();
        };
        let Some(writing) = self.writing(now.key) else {
            return true;
        };
        let lift = if held.grip.is_some() { GRIP_LIFT } else { 0.0 };
        let point = Point {
            y: point.y - lift,
            ..point
        };
        let place = writing.raw_place(writing.place_at(&self.type_setter, point));
        let (start, end) = now.range();
        let next = match (held.grip, held.word) {
            (Some(grip), _) => {
                let other = if grip.0 == FIRST_GRIP { end } else { start };
                let (caret, anchor) = (place, other);
                if caret == anchor {
                    return true;
                }
                if (caret < anchor) != (grip.0 == FIRST_GRIP) {
                    return true;
                }
                Focus {
                    caret,
                    anchor,
                    ..now
                }
            }
            (None, Some((first, last))) => Focus {
                anchor: if place < first { last } else { first },
                caret: if place < first {
                    place
                } else {
                    place.max(last)
                },
                ..now
            },
            (None, None) => return false,
        };
        self.choose(next);
        true
    }

    pub(super) fn edit_menu(&self) -> Option<(View, Rect)> {
        let now = self.chosen().filter(|_| self.has_menu)?;
        let writing = self.writing(now.key)?;
        let anchor = self.scene.chosen?;
        let (start, end) = now.range();
        let has_choice = start < end;
        let is_offered = |command: Command| match command {
            Command::Cut => has_choice && writing.is_field && !writing.is_secret,
            Command::Copy => has_choice && !writing.is_secret,
            Command::Paste => writing.is_field,
            Command::SelectAll => end - start < writing.raw_length && writing.raw_length > 0,
        };
        let buttons = (FIRST_COMMAND..)
            .zip(COMMANDS)
            .filter(|(_, (command, _))| is_offered(*command))
            .map(|(key, (_, label))| button(key, self.language.word(label)));
        let buttons: Vec<View> = buttons.collect();
        if buttons.is_empty() {
            return None;
        }
        let menu = View::styled(
            Kind::Row,
            Style {
                background: Some(Color::Surface),
                corner: 10.0,
                shadow: Some(Shadow {
                    color: Color::FadedBlack(60),
                    blur: 12.0,
                    shift: Point { x: 0.0, y: 3.0 },
                }),
                touch: TouchUse::TAPS,
                key: Some(Key(u32::MAX - 1)),
                ..Style::DEFAULT
            },
            buttons,
        );
        let size = self.layout().size_of(&menu, self.size);
        let above = anchor.origin.y - MENU_HEIGHT - MENU_MARGIN;
        let below = anchor.origin.y + anchor.size.height + MENU_MARGIN * 2.0;
        let middle = anchor.origin.x + (anchor.size.width - size.width) * 0.5;
        let furthest = self.size.width - size.width - FIELD_MARGIN;
        let origin = Point {
            x: middle.min(furthest).max(FIELD_MARGIN),
            y: if above < FIELD_MARGIN { below } else { above },
        };
        Some((menu, Rect { origin, size }))
    }

    pub(super) fn press_command(&mut self, key: Key, events: &mut Vec<Event>) -> bool {
        let command = key.0.checked_sub(FIRST_COMMAND);
        let command = command.and_then(|place| usize::try_from(place).ok());
        let Some(&(command, _)) = command.and_then(|place| COMMANDS.get(place)) else {
            return false;
        };
        let Some(now) = self.chosen() else {
            return true;
        };
        let (start, end) = now.range();
        let text = self.raw_text(now.key);
        self.has_menu = false;
        match command {
            Command::Cut | Command::Copy => {
                let part = text.get(start..end).unwrap_or_default();
                self.clips.push(Clip::Copy(part.to_owned()));
                if command == Command::Cut {
                    self.edit(&Stroke::Delete, events);
                } else {
                    self.picked = None;
                    self.focus = self.focus.map(|focus| Focus {
                        anchor: focus.caret,
                        ..focus
                    });
                }
            }
            Command::Paste => self.clips.push(Clip::Paste),
            Command::SelectAll => {
                self.choose(Focus {
                    anchor: 0,
                    caret: text.len(),
                    ..now
                });
                self.has_menu = true;
            }
        }
        true
    }

    fn raw_text(&mut self, key: Key) -> String {
        if let Some(field) = super::find_field(&mut self.view, key) {
            return field.text.clone();
        }
        self.writing(key)
            .map_or_else(String::new, |writing| writing.text.clone())
    }

    pub fn take_clips(&mut self) -> Vec<Clip> {
        core::mem::take(&mut self.clips)
    }

    pub fn paste(&mut self, text: &str) -> Vec<Event> {
        let mut events = Vec::new();
        if let Some(focus) = self.focus {
            let keeps_lines =
                super::find_field(&mut self.view, focus.key).is_some_and(|field| field.multiline);
            let text = if keeps_lines {
                text.to_owned()
            } else {
                text.replace(['\n', '\r'], " ")
            };
            self.edit(&Stroke::Text(text), &mut events);
            self.refresh();
        }
        events
    }

    pub(super) fn tap_field(&mut self, target: &Target, point: Point, had_menu: bool) {
        let count = self.count_tap(target.key, point);
        if count == 2 {
            self.choose_word(target.key, point);
            self.has_menu = true;
        } else if count > 2 {
            let length = self.raw_text(target.key).len();
            self.choose(Focus {
                key: target.key,
                anchor: 0,
                caret: length,
            });
            self.has_menu = true;
        } else if !had_menu {
            let before = self.focus_before_tap;
            self.has_menu = before.is_some() && before == self.focus;
        }
    }
}

fn button(key: u32, label: &str) -> View {
    View::styled(
        Kind::Text(label.to_owned()),
        Style {
            height: Some(MENU_HEIGHT),
            padding: Insets {
                leading: 14.0,
                trailing: 14.0,
                ..Insets::all(0.0)
            },
            align: Align::Center,
            touch: TouchUse::TAPS,
            key: Some(Key(key)),
            ..Style::DEFAULT
        },
        Vec::new(),
    )
}
