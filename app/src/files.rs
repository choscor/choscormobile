use alloc::collections::BTreeMap;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;

use choscormobile_catalog::is_file_name;

use crate::{App, AppError, Request};

pub const MOST_FILE_BYTES: usize = 4 << 20;

const PICKS: [&str; 3] = ["pickContact", "pickPhotos", "pickFile"];
const PHOTO: u8 = 1;
const FILE: u8 = 2;
const PICTURES: [&[u8]; 2] = [b"\x89PNG\r\n\x1a\n", b"\xFF\xD8\xFF"];
const DONE: &[&[u8]] = &[b"done"];

pub trait Files {
    fn save(&mut self, name: &str, contents: &[u8]) -> bool;
    fn read(&mut self, name: &str) -> Option<Vec<u8>>;
    fn delete(&mut self, name: &str) -> bool;
    fn list(&mut self) -> Vec<(String, u64)>;
}

impl Files for BTreeMap<String, Vec<u8>> {
    fn save(&mut self, name: &str, contents: &[u8]) -> bool {
        self.insert(name.into(), contents.into());
        true
    }

    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        self.get(name).cloned()
    }

    fn delete(&mut self, name: &str) -> bool {
        self.remove(name).is_some()
    }

    fn list(&mut self) -> Vec<(String, u64)> {
        self.iter()
            .map(|(name, contents)| (name.clone(), contents.len() as u64))
            .collect()
    }
}

impl Request {
    #[must_use]
    pub fn is_saving(&self) -> bool {
        self.kind == "saveFile"
    }

    #[must_use]
    pub fn picker(&self) -> Option<u8> {
        if self.is_saving() {
            let fits = is_file_name(&self.text) && self.data.len() <= MOST_FILE_BYTES;
            let is_picture = PICTURES.iter().any(|start| self.data.starts_with(start));
            return fits.then_some(if is_picture { PHOTO } else { FILE });
        }
        PICKS
            .iter()
            .position(|kind| *kind == self.kind)
            .and_then(|place| u8::try_from(place).ok())
    }

    #[must_use]
    pub fn is_about_files(&self) -> bool {
        self.kind.starts_with("file ")
    }
}

impl App {
    pub fn answer_picking(
        &mut self,
        request: &Request,
        picked: &str,
        file: Option<Vec<u8>>,
    ) -> Result<(), AppError> {
        let number = request.number;
        match (request.kind.as_str(), file) {
            ("saveFile", _) if !picked.is_empty() => self.answer(number, DONE),
            ("pickPhotos", Some(photo)) => self.answer_with_pictures(number, &[photo]),
            ("pickFile", Some(file)) => self.answer(number, &[picked.as_bytes(), &file]),
            ("pickContact", None) if !picked.is_empty() => {
                let parts: Vec<&[u8]> = picked.split('\n').map(str::as_bytes).collect();
                self.answer(number, &parts)
            }
            _ => self.answer(number, &[]),
        }
    }

    pub fn answer_about_files(
        &mut self,
        request: &Request,
        files: &mut impl Files,
        may_change: bool,
    ) -> Result<(), AppError> {
        let Request {
            number, kind, text, ..
        } = request;
        let done = |is_done| if is_done { DONE } else { &[] };
        if kind == "file list" {
            let found = files.list();
            let lengths: Vec<String> = found.iter().map(|(_, length)| length.to_string()).collect();
            let parts: Vec<&[u8]> = found
                .iter()
                .zip(&lengths)
                .flat_map(|((name, _), length)| [name.as_bytes(), length.as_bytes()])
                .collect();
            return self.answer(*number, &parts);
        }
        let is_change = matches!(kind.as_str(), "file save" | "file delete");
        if !is_file_name(text) || is_change && !may_change {
            return self.answer(*number, &[]);
        }
        match kind.as_str() {
            "file save" => {
                let fits = request.data.len() <= MOST_FILE_BYTES;
                let is_done = fits && files.save(text, &request.data);
                self.answer(*number, done(is_done))
            }
            "file delete" => {
                let is_done = files.delete(text);
                self.answer(*number, done(is_done))
            }
            "file picture" => {
                let found: Vec<Vec<u8>> = files.read(text).into_iter().collect();
                let side = str::from_utf8(&request.data)
                    .ok()
                    .and_then(|side| side.parse().ok());
                self.answer_with_small_pictures(*number, &found, side.unwrap_or(usize::MAX))
            }
            "file read" => match files.read(text) {
                Some(contents) => self.answer(*number, &[&contents]),
                None => self.answer(*number, &[]),
            },
            _ => self.answer(*number, &[]),
        }
    }
}
