use crate::connections::Connections;
use crate::name::{is_name, looks_like};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use choscormobile_package::{About, Distrust, MAKER_BYTES, Maker, Signed};
use core::fmt::Write as _;

pub const FIRST_INSTALLED: u32 = 1000;
pub const MOST_INSTALLED: usize = 48;
const SYSTEM_VERSION: &str = env!("CARGO_PKG_VERSION");
const FIELDS: usize = 4;
const LONGEST_FIELD: usize = 255;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub vietnamese: String,
    pub icon: String,
    pub color: String,
    pub version: u32,
    pub maker: Option<Maker>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    BadName,
    NameTaken,
    Full,
    Damaged,
    NoSpace,
    Unsigned,
    Old,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub app: App,
    pub refusal: Option<Refusal>,
    pub updates: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub number: u32,
    pub spot: Spot,
    pub is_update: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    number: u32,
    spot: Spot,
    app: App,
}

impl Refusal {
    const fn word(self) -> &'static str {
        match self {
            Self::BadName => "name",
            Self::NameTaken => "taken",
            Self::Full => "full",
            Self::Damaged => "damaged",
            Self::NoSpace => "space",
            Self::Unsigned => "unsigned",
            Self::Old => "old",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    built_in: Vec<App>,
    installed: Vec<Entry>,
    next: u32,
}

impl Offer {
    #[must_use]
    pub fn read(file: &[u8]) -> Self {
        let signed = match Signed::open(file) {
            Ok(signed) => signed,
            Err(Distrust::Unsigned) => return Self::refused(Refusal::Unsigned),
            Err(Distrust::Changed) => return Self::refused(Refusal::Damaged),
        };
        let Some(about) = About::read(signed.contents) else {
            return Self::refused(Refusal::Damaged);
        };
        Self {
            app: App {
                maker: Some(signed.maker),
                ..App::from(&about)
            },
            refusal: None,
            updates: None,
        }
    }

    fn refused(refusal: Refusal) -> Self {
        Self {
            app: App::default(),
            refusal: Some(refusal),
            updates: None,
        }
    }

    pub fn compare(&mut self, catalog: &Catalog) {
        if self.refusal.is_some() {
            return;
        }
        match catalog.check(&self.app) {
            Ok(updates) => self.updates = updates,
            Err(refusal) => self.refusal = Some(refusal),
        }
    }
}

impl Spot {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    #[must_use]
    pub const fn file(self) -> &'static str {
        match self {
            Self::First => "package",
            Self::Second => "package 2",
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self {
            name: String::new(),
            vietnamese: String::new(),
            icon: "warning".into(),
            color: "#8A6D5A".into(),
            version: 1,
            maker: None,
        }
    }
}

impl From<&About> for App {
    fn from(about: &About) -> Self {
        Self {
            name: about.name().into(),
            vietnamese: about.vietnamese().into(),
            icon: about.icon().into(),
            color: about.color().into(),
            version: about.version(),
            maker: None,
        }
    }
}

impl App {
    fn names(&self) -> impl Iterator<Item = &str> + Clone {
        [self.name.as_str(), self.vietnamese.as_str()]
            .into_iter()
            .filter(|name| !name.is_empty())
    }

    const fn fields(&self) -> [&String; FIELDS] {
        [&self.name, &self.vietnamese, &self.icon, &self.color]
    }

    fn describe(&self, text: &mut String, kind: &str, number: u32, note: &str) {
        let [name, vietnamese, icon, color] = self.fields();
        let _ = write!(
            text,
            "{kind}\t{number}\t{note}\t{icon}\t{color}\t{name}\t{vietnamese}"
        );
    }

    fn is_allowed(&self) -> bool {
        !self.name.is_empty()
            && self.names().all(is_name)
            && self.fields().iter().all(|field| {
                field.len() <= LONGEST_FIELD && !field.contains(|letter: char| letter.is_control())
            })
    }

    fn is_same(&self, other: &Self) -> bool {
        self.maker == other.maker && self.name == other.name
    }

    fn looks_like(&self, other: &Self) -> bool {
        self.names()
            .any(|name| other.names().any(|taken| looks_like(name, taken)))
    }
}

impl Catalog {
    #[must_use]
    pub const fn new(built_in: Vec<App>) -> Self {
        Self {
            built_in,
            installed: Vec::new(),
            next: FIRST_INSTALLED,
        }
    }

    pub fn apps(&self) -> impl Iterator<Item = (u32, &App)> {
        let installed = self
            .installed
            .iter()
            .map(|Entry { number, app, .. }| (*number, app));
        (0..).zip(&self.built_in).chain(installed)
    }

    #[must_use]
    pub fn is_installed(&self, number: u32) -> bool {
        self.spot(number).is_some()
    }

    #[must_use]
    pub fn spot(&self, number: u32) -> Option<Spot> {
        let mut entries = self.installed.iter();
        entries
            .find(|entry| entry.number == number)
            .map(|entry| entry.spot)
    }

    pub fn check(&self, app: &App) -> Result<Option<u32>, Refusal> {
        if !app.is_allowed() {
            return Err(Refusal::BadName);
        }
        if app.maker.is_none() {
            return Err(Refusal::Unsigned);
        }
        let before = self.installed.iter().find(|entry| entry.app.is_same(app));
        let updates = before.map(|entry| entry.number);
        let mut others = self.apps().filter(|(number, _)| Some(*number) != updates);
        if others.any(|(_, taken)| taken.looks_like(app)) {
            return Err(Refusal::NameTaken);
        }
        if let Some(before) = before {
            return if app.version > before.app.version {
                Ok(updates)
            } else {
                Err(Refusal::Old)
            };
        }
        if self.installed.len() >= MOST_INSTALLED || self.next == u32::MAX {
            return Err(Refusal::Full);
        }
        Ok(None)
    }

    pub fn install(&mut self, app: App) -> Result<Placed, Refusal> {
        let updates = self.check(&app)?;
        let mut entries = self.installed.iter_mut();
        if let Some(entry) = entries.find(|entry| Some(entry.number) == updates) {
            entry.spot = entry.spot.other();
            entry.app = app;
            return Ok(Placed {
                number: entry.number,
                spot: entry.spot,
                is_update: true,
            });
        }
        let (number, spot) = (self.next, Spot::First);
        self.next += 1;
        self.installed.push(Entry { number, spot, app });
        Ok(Placed {
            number,
            spot,
            is_update: false,
        })
    }

    pub fn remove(&mut self, number: u32) -> bool {
        let before = self.installed.len();
        self.installed.retain(|entry| entry.number != number);
        self.installed.len() < before
    }

    const fn origin(number: u32) -> &'static str {
        if number >= FIRST_INSTALLED {
            "installed"
        } else {
            "builtin"
        }
    }

    pub fn describe_space(
        &self,
        (free, all): (u64, u64),
        used: impl Fn(u32) -> u64,
        connections: &Connections,
    ) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "space\t{free}\t{all}\t{SYSTEM_VERSION}");
        for (number, app) in self.apps() {
            let used = format!("{}", used(number));
            app.describe(&mut text, Self::origin(number), number, &used);
            let _ = writeln!(text, "\t{}", connections.word(number));
        }
        text
    }

    #[must_use]
    pub fn describe(&self, offer: Option<&Offer>) -> String {
        let mut text = String::new();
        for (number, app) in self.apps() {
            app.describe(&mut text, Self::origin(number), number, "");
            text.push('\n');
        }
        if let Some(offer) = offer {
            let refusal = offer.refusal.map_or("", Refusal::word);
            let number = offer.updates.unwrap_or(0);
            offer.app.describe(&mut text, "offer", number, refusal);
            text.push('\n');
        }
        text
    }

    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let mut bytes = self.next.to_le_bytes().to_vec();
        for Entry { number, spot, app } in &self.installed {
            bytes.extend(number.to_le_bytes());
            bytes.push(u8::from(*spot == Spot::Second));
            bytes.extend(app.version.to_le_bytes());
            bytes.extend(app.maker.map_or([0; MAKER_BYTES], |maker| maker.bytes()));
            for field in app.fields() {
                bytes.push(u8::try_from(field.len()).unwrap_or(u8::MAX));
                bytes.extend(field.bytes().take(LONGEST_FIELD));
            }
        }
        bytes
    }

    #[must_use]
    pub fn unpack(built_in: Vec<App>, mut bytes: &[u8]) -> Option<Self> {
        let next = take_number(&mut bytes)?;
        let mut installed: Vec<Entry> = Vec::new();
        let mut least = FIRST_INSTALLED;
        while !bytes.is_empty() {
            let number = take_number(&mut bytes)?;
            let spot = match take::<1>(&mut bytes)? {
                [0] => Spot::First,
                [1] => Spot::Second,
                _ => return None,
            };
            let app = App {
                version: take_number(&mut bytes)?,
                maker: Some(Maker::from_bytes(&take(&mut bytes)?)),
                name: take_field(&mut bytes)?,
                vietnamese: take_field(&mut bytes)?,
                icon: take_field(&mut bytes)?,
                color: take_field(&mut bytes)?,
            };
            if number < least || number >= next || app.version == 0 || !app.is_allowed() {
                return None;
            }
            least = number + 1;
            installed.push(Entry { number, spot, app });
        }
        (next >= FIRST_INSTALLED && installed.len() <= MOST_INSTALLED).then_some(Self {
            built_in,
            installed,
            next,
        })
    }
}

fn take_number(bytes: &mut &[u8]) -> Option<u32> {
    take(bytes).map(u32::from_le_bytes)
}

fn take<const COUNT: usize>(bytes: &mut &[u8]) -> Option<[u8; COUNT]> {
    let (taken, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(*taken)
}

fn take_field(bytes: &mut &[u8]) -> Option<String> {
    let (length, rest) = bytes.split_first()?;
    let (field, rest) = rest.split_at_checked(usize::from(*length))?;
    *bytes = rest;
    core::str::from_utf8(field).ok().map(String::from)
}
