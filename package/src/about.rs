use crate::{ICONS, Saved, split_sized};
use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::String;

pub const ABOUT: &str = "about:";
const COLOR: &str = "about:color";
const ICON: &str = "about:icon";
const NAME: &str = "about:name";
const VIETNAMESE: &str = "about:name:vi";
const VERSION: &str = "about:version";
const FIRST_VERSION: u32 = 1;
const LONGEST_NAME: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    name: String,
    vietnamese: String,
    icon: String,
    color: String,
    version: u32,
}

impl About {
    #[must_use]
    pub fn read(package: &[u8]) -> Option<Self> {
        let (color, rest) = field(package, COLOR)?;
        let (icon, rest) = field(rest, ICON)?;
        let (name, rest) = field(rest, NAME)?;
        let about = Self::new(name, icon, color)?;
        let (about, rest) = match field(rest, VIETNAMESE) {
            Some((vietnamese, rest)) => (about.in_vietnamese(vietnamese)?, rest),
            None => (about, rest),
        };
        let (about, rest) = match field(rest, VERSION) {
            Some((version, rest)) => (about.with_version(version)?, rest),
            None => (about, rest),
        };
        let (next, _) = split_sized(rest)?;
        (!next.starts_with(ABOUT.as_bytes())).then_some(about)
    }

    #[must_use]
    pub fn new(name: &str, icon: &str, color: &str) -> Option<Self> {
        let digits = color.strip_prefix('#')?;
        let is_color = digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        (is_color && is_name(name) && ICONS.contains(&icon)).then(|| Self {
            name: name.to_owned(),
            vietnamese: String::new(),
            icon: icon.to_owned(),
            color: color.to_owned(),
            version: FIRST_VERSION,
        })
    }

    #[must_use]
    pub fn in_vietnamese(self, name: &str) -> Option<Self> {
        is_name(name).then(|| Self {
            vietnamese: name.to_owned(),
            ..self
        })
    }

    #[must_use]
    pub fn with_version(self, text: &str) -> Option<Self> {
        let version = text.parse().ok()?;
        (version > 0 && format!("{version}") == text).then_some(Self { version, ..self })
    }

    #[must_use]
    pub const fn version(&self) -> u32 {
        self.version
    }

    #[must_use]
    pub fn vietnamese(&self) -> &str {
        &self.vietnamese
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn icon(&self) -> &str {
        &self.icon
    }

    #[must_use]
    pub fn color(&self) -> &str {
        &self.color
    }

    pub fn write(&self, parts: &mut Saved) {
        for (field, text) in [(COLOR, &self.color), (ICON, &self.icon), (NAME, &self.name)] {
            parts.insert(field.to_owned(), text.clone().into_bytes());
        }
        if !self.vietnamese.is_empty() {
            let name = self.vietnamese.clone().into_bytes();
            parts.insert(VIETNAMESE.to_owned(), name);
        }
        if self.version != FIRST_VERSION {
            let version = format!("{}", self.version).into_bytes();
            parts.insert(VERSION.to_owned(), version);
        }
    }
}

fn is_name(name: &str) -> bool {
    (1..=LONGEST_NAME).contains(&name.chars().take(LONGEST_NAME + 1).count())
        && !name.contains(char::is_control)
        && name.trim() == name
}

fn field<'a>(bytes: &'a [u8], wanted: &str) -> Option<(&'a str, &'a [u8])> {
    let (name, rest) = split_sized(bytes)?;
    let (text, rest) = split_sized(rest)?;
    (name == wanted.as_bytes()).then_some(())?;
    Some((str::from_utf8(text).ok()?, rest))
}
