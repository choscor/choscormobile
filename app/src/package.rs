use crate::{AppError, Program, Saved, pack, unpack_all};
use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use choscormobile_luau::compile;

const SOURCE: &str = "source:";
const PICTURE: &str = "picture:";
const MAIN: &str = "app";
const MODULE: &str = "app/";
const MOST_MODULES: usize = 256;
const MOST_SOURCE: usize = 1 << 20;
const LONGEST_NAME: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    pub main: String,
    pub modules: Vec<(String, String)>,
    pub pictures: Vec<(String, Vec<u8>)>,
}

impl Package {
    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let mut parts = Saved::new();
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
        for (name, bytes) in parts {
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

impl Program {
    pub fn system(kit: &[(&str, &str)]) -> Result<Self, AppError> {
        let mut program = Self::default();
        for &(name, source) in kit {
            program.modules.push((name.to_owned(), compile(source)?));
        }
        Ok(program)
    }

    pub fn add(&mut self, package: &Package) -> Result<(), AppError> {
        let own = package.modules.iter();
        let own = own.map(|(name, source)| (format!("{MODULE}{name}"), source));
        for (name, source) in [(MAIN.to_owned(), &package.main)].into_iter().chain(own) {
            self.modules.push((name, compile(source)?));
        }
        self.pictures.extend(package.pictures.iter().cloned());
        Ok(())
    }
}
