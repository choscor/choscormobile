#![no_std]

extern crate alloc;

mod about;
mod icons;
mod signed;
mod widget;

use alloc::borrow::ToOwned as _;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use about::ABOUT;
pub use about::About;
pub use choscormobile_signature::{MAKER_BYTES, Maker, SECRET_BYTES, Secret};
pub use icons::ICONS;
pub use signed::{Distrust, SIGNED_BYTES, Signed, sign};
pub use widget::{
    Control, Extent, Face, LiveCard, MOST_LIVE_BYTES, MOST_WIDGET_SET_BYTES, Moment, Widget,
};

pub type Saved = BTreeMap<String, Vec<u8>>;

const SOURCE: &str = "source:";
const PICTURE: &str = "picture:";
pub const MAIN: &str = "app";
pub const MODULE: &str = "app/";
const MOST_MODULES: usize = 256;
const MOST_SOURCE: usize = 1 << 20;
const LONGEST_NAME: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    pub about: Option<About>,
    pub main: String,
    pub modules: Vec<(String, String)>,
    pub pictures: Vec<(String, Vec<u8>)>,
}

impl Package {
    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let mut parts = Saved::new();
        if let Some(about) = &self.about {
            about.write(&mut parts);
        }
        parts.insert(format!("{SOURCE}{MAIN}"), self.main.clone().into_bytes());
        for (name, source) in &self.modules {
            parts.insert(
                format!("{SOURCE}{MODULE}{name}"),
                source.clone().into_bytes(),
            );
        }
        for (name, picture) in &self.pictures {
            parts.insert(format!("{PICTURE}{name}"), picture.clone());
        }
        pack(&parts)
    }

    #[must_use]
    pub fn unpack(bytes: &[u8]) -> Option<Self> {
        let parts = unpack_all(bytes)?;
        if pack(&parts) != bytes {
            return None;
        }
        let mut main = None;
        let mut package = Self::default();
        if parts.keys().any(|name| name.starts_with(ABOUT)) {
            package.about = Some(About::read(bytes)?);
        }
        let parts = parts.into_iter();
        for (name, bytes) in parts.filter(|(name, _)| !name.starts_with(ABOUT)) {
            if let Some(name) = name.strip_prefix(SOURCE) {
                let source = String::from_utf8(bytes).ok()?;
                if name == MAIN {
                    main = Some(source);
                } else {
                    let name = name.strip_prefix(MODULE).filter(|name| is_name(name))?;
                    package.modules.push((name.to_owned(), source));
                }
            } else {
                let name = name.strip_prefix(PICTURE).filter(|name| is_name(name))?;
                package.pictures.push((name.to_owned(), bytes));
            }
        }
        package.main = main?;
        package.is_small_enough().then_some(package)
    }

    fn is_small_enough(&self) -> bool {
        let sources = self.modules.iter().map(|(_, source)| source.len());
        self.modules.len() <= MOST_MODULES
            && self.main.len() + sources.sum::<usize>() <= MOST_SOURCE
    }
}

fn is_name(name: &str) -> bool {
    name.len() <= LONGEST_NAME
        && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
        && !name.contains(char::is_control)
}

#[must_use]
pub fn split_sized(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (size, rest) = bytes.split_first_chunk()?;
    rest.split_at_checked(usize::try_from(u32::from_le_bytes(*size)).ok()?)
}

#[must_use]
pub fn unpack(bytes: &[u8]) -> Option<(String, Vec<u8>, &[u8])> {
    let (name, rest) = split_sized(bytes)?;
    let (value, rest) = split_sized(rest)?;
    Some((String::from_utf8(name.to_vec()).ok()?, value.to_vec(), rest))
}

#[must_use]
pub fn pack(saved: &Saved) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in saved
        .iter()
        .flat_map(|(name, value)| [name.as_bytes(), value])
    {
        bytes.extend(u32::try_from(part.len()).unwrap_or(0).to_le_bytes());
        bytes.extend(part);
    }
    bytes
}

#[must_use]
pub fn unpack_all(mut bytes: &[u8]) -> Option<Saved> {
    let mut saved = Saved::new();
    while !bytes.is_empty() {
        let (name, value, rest) = unpack(bytes)?;
        saved.insert(name, value);
        bytes = rest;
    }
    Some(saved)
}
