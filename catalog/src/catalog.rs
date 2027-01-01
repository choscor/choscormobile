use crate::name::{is_name, looks_like};
use alloc::string::String;
use alloc::vec::Vec;
use choscormobile_package::About;
use core::fmt::Write as _;

pub const FIRST_INSTALLED: u32 = 1000;
pub const MOST_INSTALLED: usize = 48;
const FIELDS: usize = 4;
const LONGEST_FIELD: usize = 255;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub vietnamese: String,
    pub icon: String,
    pub color: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    BadName,
    NameTaken,
    Full,
    Damaged,
    NoSpace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub app: App,
    pub refusal: Option<Refusal>,
}

impl Refusal {
    const fn word(self) -> &'static str {
        match self {
            Self::BadName => "name",
            Self::NameTaken => "taken",
            Self::Full => "full",
            Self::Damaged => "damaged",
            Self::NoSpace => "space",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    built_in: Vec<App>,
    installed: Vec<(u32, App)>,
    next: u32,
}

impl Offer {
    #[must_use]
    pub fn read(package: &[u8]) -> Self {
        About::read(package).map_or_else(Self::damaged, |about| Self {
            app: App::from(&about),
            refusal: None,
        })
    }

    #[must_use]
    pub fn damaged() -> Self {
        Self {
            app: App::default(),
            refusal: Some(Refusal::Damaged),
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

    fn describe(&self, text: &mut String, kind: &str, number: u32, refusal: &str) {
        let [name, vietnamese, icon, color] = self.fields();
        let _ = writeln!(
            text,
            "{kind}\t{number}\t{refusal}\t{icon}\t{color}\t{name}\t{vietnamese}"
        );
    }

    fn is_allowed(&self) -> bool {
        !self.name.is_empty()
            && self.names().all(is_name)
            && self.fields().iter().all(|field| {
                field.len() <= LONGEST_FIELD && !field.contains(|letter: char| letter.is_control())
            })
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
        let installed = self.installed.iter().map(|(number, app)| (*number, app));
        (0..).zip(&self.built_in).chain(installed)
    }

    #[must_use]
    pub fn is_installed(&self, number: u32) -> bool {
        self.installed.iter().any(|(taken, _)| *taken == number)
    }

    pub fn check(&self, app: &App) -> Result<(), Refusal> {
        if !app.is_allowed() {
            return Err(Refusal::BadName);
        }
        if self.apps().any(|(_, taken)| taken.looks_like(app)) {
            return Err(Refusal::NameTaken);
        }
        if self.installed.len() >= MOST_INSTALLED || self.next == u32::MAX {
            return Err(Refusal::Full);
        }
        Ok(())
    }

    pub fn install(&mut self, app: App) -> Result<u32, Refusal> {
        self.check(&app)?;
        let number = self.next;
        self.next += 1;
        self.installed.push((number, app));
        Ok(number)
    }

    pub fn remove(&mut self, number: u32) -> bool {
        let before = self.installed.len();
        self.installed.retain(|(taken, _)| *taken != number);
        self.installed.len() < before
    }

    #[must_use]
    pub fn describe(&self, offer: Option<&Offer>) -> String {
        let mut text = String::new();
        for (number, app) in self.apps() {
            let origin = if self.is_installed(number) {
                "installed"
            } else {
                "builtin"
            };
            app.describe(&mut text, origin, number, "");
        }
        if let Some(offer) = offer {
            let refusal = offer.refusal.map_or("", Refusal::word);
            offer.app.describe(&mut text, "offer", 0, refusal);
        }
        text
    }

    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let mut bytes = self.next.to_le_bytes().to_vec();
        for (number, app) in &self.installed {
            bytes.extend(number.to_le_bytes());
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
        let mut installed: Vec<(u32, App)> = Vec::new();
        let mut least = FIRST_INSTALLED;
        while !bytes.is_empty() {
            let number = take_number(&mut bytes)?;
            let app = App {
                name: take_field(&mut bytes)?,
                vietnamese: take_field(&mut bytes)?,
                icon: take_field(&mut bytes)?,
                color: take_field(&mut bytes)?,
            };
            if number < least || number >= next || !app.is_allowed() {
                return None;
            }
            least = number + 1;
            installed.push((number, app));
        }
        (next >= FIRST_INSTALLED && installed.len() <= MOST_INSTALLED).then_some(Self {
            built_in,
            installed,
            next,
        })
    }
}

fn take_number(bytes: &mut &[u8]) -> Option<u32> {
    let (number, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(u32::from_le_bytes(*number))
}

fn take_field(bytes: &mut &[u8]) -> Option<String> {
    let (length, rest) = bytes.split_first()?;
    let (field, rest) = rest.split_at_checked(usize::from(*length))?;
    *bytes = rest;
    core::str::from_utf8(field).ok().map(String::from)
}
