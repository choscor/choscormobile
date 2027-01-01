use crate::{ICONS, Saved, split_sized};
use alloc::borrow::ToOwned as _;
use alloc::string::String;

pub const ABOUT: &str = "about:";
const COLOR: &str = "about:color";
const ICON: &str = "about:icon";
const NAME: &str = "about:name";
const LONGEST_NAME: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    name: String,
    icon: String,
    color: String,
}

impl About {
    #[must_use]
    pub fn read(package: &[u8]) -> Option<Self> {
        let (color, rest) = field(package, COLOR)?;
        let (icon, rest) = field(rest, ICON)?;
        let (name, rest) = field(rest, NAME)?;
        let (next, _) = split_sized(rest)?;
        (!next.starts_with(ABOUT.as_bytes())).then_some(())?;
        Self::new(name, icon, color)
    }

    #[must_use]
    pub fn new(name: &str, icon: &str, color: &str) -> Option<Self> {
        let digits = color.strip_prefix('#')?;
        let is_color = digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
        let is_name = (1..=LONGEST_NAME).contains(&name.chars().take(LONGEST_NAME + 1).count())
            && !name.contains(char::is_control)
            && name.trim() == name;
        (is_color && is_name && ICONS.contains(&icon)).then(|| Self {
            name: name.to_owned(),
            icon: icon.to_owned(),
            color: color.to_owned(),
        })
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
    }
}

fn field<'a>(bytes: &'a [u8], wanted: &str) -> Option<(&'a str, &'a [u8])> {
    let (name, rest) = split_sized(bytes)?;
    let (text, rest) = split_sized(rest)?;
    (name == wanted.as_bytes()).then_some(())?;
    Some((str::from_utf8(text).ok()?, rest))
}
