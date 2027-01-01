use alloc::borrow::ToOwned as _;
use alloc::string::String;
use alloc::vec::Vec;

use crate::{ICONS, split_sized};

pub const MOST_WIDGET_SET_BYTES: usize = 256 << 10;
const MOST_WIDGET_BYTES: usize = 64 << 10;
const MOST_WIDGETS: usize = 16;
const MOST_LIVE: usize = 2;
pub const MOST_LIVE_BYTES: usize = 64 << 10;
const MOST_CONTROLS: usize = 8;
const MOST_MOMENTS: usize = 32;
const LONGEST_NAME: usize = 64;
const LONGEST_TITLE: usize = 48;
const LONGEST_ABOUT: usize = 200;
const LONGEST_LINK: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Extent {
    Small,
    Medium,
    Large,
    Compact,
    Expanded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Widget {
    pub name: String,
    pub title: String,
    pub about: String,
    pub faces: Vec<Face>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveCard {
    pub about: String,
    pub ends: Option<u32>,
    pub views: Vec<(String, Vec<u8>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub extent: Extent,
    pub moments: Vec<Moment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    pub minute: u32,
    pub link: String,
    pub view: Vec<u8>,
}

impl Extent {
    const ALL: [Self; 5] = [
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::Compact,
        Self::Expanded,
    ];

    pub const HOME: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    #[must_use]
    pub const fn is_live(self) -> bool {
        matches!(self, Self::Compact | Self::Expanded)
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::Compact => "compact",
            Self::Expanded => "expanded",
        }
    }
}

impl Widget {
    #[must_use]
    pub fn read_all(bytes: &[u8]) -> Option<Vec<Self>> {
        let widgets = Self::read_any(bytes, MOST_WIDGETS, MOST_WIDGET_SET_BYTES)?;
        let is_home = |face: &Face| !face.extent.is_live();
        let faces = widgets.iter().flat_map(|widget| &widget.faces).all(is_home);
        faces.then_some(widgets)
    }

    #[must_use]
    pub fn read_live(bytes: &[u8]) -> Option<Vec<Self>> {
        let cards = Self::read_any(bytes, MOST_LIVE, MOST_LIVE_BYTES)?;
        let is_live = |face: &Face| face.extent.is_live() && face.moments.len() <= 1;
        let faces = cards.iter().flat_map(|card| &card.faces).all(is_live);
        faces.then_some(cards)
    }

    fn read_any(mut bytes: &[u8], most: usize, most_bytes: usize) -> Option<Vec<Self>> {
        if bytes.len() > most_bytes {
            return None;
        }
        let mut widgets: Vec<Self> = Vec::new();
        while !bytes.is_empty() {
            let (widget, rest) = split_sized(bytes)?;
            let widget = Self::read(widget)?;
            if widgets.len() >= most || widgets.iter().any(|known| known.name == widget.name) {
                return None;
            }
            widgets.push(widget);
            bytes = rest;
        }
        Some(widgets)
    }

    #[must_use]
    pub fn write_all(widgets: &[Self]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for widget in widgets {
            push(&mut bytes, &widget.write());
        }
        bytes
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MOST_WIDGET_BYTES {
            return None;
        }
        let (name, rest) = words(bytes, LONGEST_NAME)?;
        let (title, rest) = words(rest, LONGEST_TITLE)?;
        let (about, mut rest) = words(rest, LONGEST_ABOUT)?;
        let mut faces: Vec<Face> = Vec::new();
        while let Some((&extent, after)) = rest.split_first() {
            let extent = *Extent::ALL.get(usize::from(extent))?;
            let (moments, after) = split_sized(after)?;
            if faces.last().is_some_and(|last| last.extent >= extent) {
                return None;
            }
            let moments = Moment::read_all(moments)?;
            faces.push(Face { extent, moments });
            rest = after;
        }
        (!name.is_empty() && !title.is_empty() && !faces.is_empty()).then_some(Self {
            name,
            title,
            about,
            faces,
        })
    }

    fn write(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for text in [&self.name, &self.title, &self.about] {
            push(&mut bytes, text.as_bytes());
        }
        for face in &self.faces {
            bytes.push(face.extent as u8);
            let mut moments = Vec::new();
            for moment in &face.moments {
                moments.extend(moment.minute.to_le_bytes());
                push(&mut moments, moment.link.as_bytes());
                push(&mut moments, &moment.view);
            }
            push(&mut bytes, &moments);
        }
        bytes
    }
}

impl Face {
    #[must_use]
    pub fn at(&self, minute: u32) -> Option<&Moment> {
        let mut shown = self.moments.iter().rev();
        let latest = shown.find(|moment| moment.minute <= minute);
        latest.or_else(|| self.moments.first())
    }

    #[must_use]
    pub fn next_change(&self, minute: u32) -> Option<u32> {
        let mut later = self.moments.iter().skip(1).map(|moment| moment.minute);
        later.find(|&start| start > minute)
    }
}

impl Moment {
    fn read_all(mut bytes: &[u8]) -> Option<Vec<Self>> {
        let mut moments: Vec<Self> = Vec::new();
        while !bytes.is_empty() {
            let (minute, rest) = bytes.split_first_chunk()?;
            let minute = u32::from_le_bytes(*minute);
            let (link, rest) = words(rest, LONGEST_LINK)?;
            let (view, rest) = split_sized(rest)?;
            let is_later = moments.last().is_none_or(|last| last.minute < minute);
            if !is_later || moments.len() >= MOST_MOMENTS {
                return None;
            }
            moments.push(Self {
                minute,
                link,
                view: view.to_owned(),
            });
            bytes = rest;
        }
        Some(moments)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub name: String,
    pub title: String,
    pub icon: String,
    pub is_on: Option<bool>,
}

impl Control {
    #[must_use]
    pub fn read_all(mut bytes: &[u8]) -> Option<Vec<Self>> {
        let mut controls: Vec<Self> = Vec::new();
        while !bytes.is_empty() {
            let (name, rest) = words(bytes, LONGEST_NAME)?;
            let (title, rest) = words(rest, LONGEST_TITLE)?;
            let (icon, rest) = words(rest, LONGEST_NAME)?;
            let (state, rest) = rest.split_first()?;
            let is_on = *[Some(false), Some(true), None].get(usize::from(*state))?;
            let is_known = ICONS.contains(&icon.as_str());
            let is_double = controls.iter().any(|known| known.name == name);
            let is_full = controls.len() >= MOST_CONTROLS;
            if name.is_empty() || title.is_empty() || !is_known || is_double || is_full {
                return None;
            }
            controls.push(Self {
                name,
                title,
                icon,
                is_on,
            });
            bytes = rest;
        }
        Some(controls)
    }

    #[must_use]
    pub fn write_all(controls: &[Self]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for control in controls {
            for text in [&control.name, &control.title, &control.icon] {
                push(&mut bytes, text.as_bytes());
            }
            bytes.push(control.is_on.map_or(2, u8::from));
        }
        bytes
    }
}

fn words(bytes: &[u8], most: usize) -> Option<(String, &[u8])> {
    let (text, rest) = split_sized(bytes)?;
    let text = str::from_utf8(text).ok()?;
    let is_plain = text.len() <= most && !text.contains(char::is_control);
    is_plain.then(|| (text.to_owned(), rest))
}

fn push(bytes: &mut Vec<u8>, part: &[u8]) {
    bytes.extend(u32::try_from(part.len()).unwrap_or(0).to_le_bytes());
    bytes.extend(part);
}
