use alloc::string::String;
use alloc::vec::Vec;

use crate::geometry::Rect;
use crate::view::{Key, Kind, Meaning, Role, TouchUse, View};

#[derive(Clone, Debug, PartialEq)]
pub struct Spoken {
    pub key: Option<Key>,
    pub label: String,
    pub value: String,
    pub hint: String,
    pub language: String,
    pub group: String,
    pub listens: Option<Key>,
    pub role: Role,
    pub area: Rect,
    pub is_chosen: bool,
    pub is_disabled: bool,
    pub adjusts: bool,
    source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Words,
    Name,
}

impl Spoken {
    fn plain(label: &str, area: Rect, source: Source) -> Self {
        Self {
            key: None,
            label: label.into(),
            value: String::new(),
            hint: String::new(),
            language: String::new(),
            group: String::new(),
            listens: None,
            role: Role::Plain,
            area,
            is_chosen: false,
            is_disabled: false,
            adjusts: false,
            source,
        }
    }

    const fn takes_part(&self) -> bool {
        self.key.is_none() && matches!(self.role, Role::Plain | Role::Picture)
    }
}

#[derive(Debug, Default)]
pub struct Speech {
    items: Vec<Spoken>,
    dropped: usize,
}

impl Speech {
    pub const fn place(&self) -> usize {
        self.dropped + self.items.len()
    }

    pub fn move_areas(&mut self, start: usize, place: impl Fn(Rect) -> Rect) {
        for item in self
            .items
            .iter_mut()
            .skip(start.saturating_sub(self.dropped))
        {
            item.area = place(item.area);
        }
    }

    pub fn into_items(self) -> Vec<Spoken> {
        let is_heard = |item: &Spoken| item.source == Source::Words;
        self.items.into_iter().filter(is_heard).collect()
    }
}

fn all_text(view: &View) -> String {
    let own = match &view.kind {
        Kind::Text(text) => text.as_str(),
        _ => "",
    };
    view.children.iter().fold(own.into(), |mut text, child| {
        text.push_str(&all_text(child));
        text
    })
}

fn own_words(view: &View, area: Rect) -> Option<Spoken> {
    match &view.kind {
        Kind::Text(_) => Some(Spoken::plain(&all_text(view), area, Source::Words)),
        Kind::Icon(icon) => Some(Spoken::plain(icon.name(), area, Source::Name)),
        Kind::Picture(shown) => Some(Spoken {
            role: Role::Picture,
            ..Spoken::plain(&shown.name, area, Source::Name)
        }),
        Kind::Field(field) => Some(Spoken {
            key: view.style.key,
            value: if field.secure {
                field.text.chars().map(|_| '•').collect()
            } else {
                field.text.clone()
            },
            role: Role::Field,
            ..Spoken::plain(&field.placeholder, area, Source::Words)
        }),
        _ => None,
    }
}

fn joined(parts: &[Spoken]) -> String {
    let has_words = parts.iter().any(|part| part.source == Source::Words);
    let mut label = String::new();
    for part in parts {
        let is_spare = has_words && part.source == Source::Name;
        if !part.label.is_empty() && !is_spare {
            if !label.is_empty() {
                label.push_str(", ");
            }
            label.push_str(&part.label);
        }
    }
    label
}

fn change(text: &mut String, given: &str) {
    if !given.is_empty() {
        *text = given.into();
    }
}

fn describe(item: &mut Spoken, meaning: &Meaning) {
    change(&mut item.label, &meaning.label);
    change(&mut item.value, &meaning.value);
    change(&mut item.hint, &meaning.hint);
    change(&mut item.language, &meaning.language);
    change(&mut item.group, &meaning.group);
    item.source = Source::Words;
    if meaning.role != Role::Plain {
        item.role = meaning.role;
    }
    item.is_chosen |= meaning.chosen;
}

pub fn finish(view: &View, area: Rect, is_disabled: bool, start: usize, speech: &mut Speech) {
    gather(view, area, is_disabled, start, speech);
    if view.style.touch.includes(TouchUse::LISTENS)
        && let Some(first) = speech.items.get_mut(start.saturating_sub(speech.dropped))
    {
        first.listens = view.style.key;
    }
}

fn gather(view: &View, area: Rect, is_disabled: bool, start: usize, speech: &mut Speech) {
    let start = start.saturating_sub(speech.dropped);
    let Speech {
        items: spoken,
        dropped,
    } = speech;
    let touch = view.style.touch;
    let meaning = view.style.meaning.as_deref();
    if meaning.is_some_and(|meaning| meaning.hidden) {
        spoken.truncate(start);
        return;
    }
    let covers = touch.includes(TouchUse::BLOCKS);
    let start = if covers {
        spoken.drain(..start);
        *dropped += start;
        0
    } else {
        start
    };
    spoken.extend(own_words(view, area).map(|words| Spoken {
        is_disabled,
        ..words
    }));
    let takes_ring = touch.includes(TouchUse::TAKES_RING)
        && spoken.iter().skip(start).all(|part| part.key.is_none());
    let acts = !covers
        && (touch.includes(TouchUse::TAPS) || touch.includes(TouchUse::ADJUSTS) || takes_ring);
    if !acts {
        let Some(meaning) = meaning else {
            return;
        };
        let mut others = spoken
            .iter_mut()
            .skip(start)
            .filter(|part| !part.takes_part());
        if let (Some(only), None) = (others.next(), others.next()) {
            describe(only, meaning);
            return;
        }
    }
    let (parts, mut rest): (Vec<_>, Vec<_>) = spoken.drain(start..).partition(Spoken::takes_part);
    let role = if touch.includes(TouchUse::TAPS) {
        Role::Button
    } else if parts.iter().all(|part| part.role == Role::Picture) && !parts.is_empty() {
        Role::Picture
    } else {
        Role::Plain
    };
    let mut whole = Spoken {
        key: view.style.key.filter(|_| acts),
        role,
        is_disabled,
        adjusts: touch.includes(TouchUse::ADJUSTS),
        ..Spoken::plain(&joined(&parts), area, Source::Words)
    };
    describe(&mut whole, meaning.unwrap_or(&Meaning::default()));
    if !whole.label.is_empty() || !whole.value.is_empty() {
        spoken.push(whole);
    }
    spoken.append(&mut rest);
}
