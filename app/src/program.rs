use crate::{AppError, Package, Program};
use alloc::borrow::ToOwned as _;
use alloc::format;
use choscormobile_luau::compile;
use choscormobile_package::{MAIN, MODULE};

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
