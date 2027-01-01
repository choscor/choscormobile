use crate::error::StoreError;
use crate::object::{ENCODED_BYTES, Object};
use crate::seal::{KEY_BYTES, Key};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

pub const MOST_NAME_BYTES: usize = 64;
pub const MOST_FILES: usize = 1024;
pub const MOST_APPS: usize = 128;

const TABLE_ENTRY_BYTES: usize = 4 + KEY_BYTES + ENCODED_BYTES;

pub type Files = BTreeMap<Vec<u8>, Object>;

#[derive(Clone)]
pub struct TableEntry {
    pub app: u32,
    pub key: Key,
    pub listing: Object,
}

pub const fn is_name(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= MOST_NAME_BYTES
}

pub fn encode_files(files: &Files) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (name, object) in files {
        bytes.push(u8::try_from(name.len()).expect("names are checked when a file is made"));
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(&object.encode());
    }
    bytes
}

pub fn decode_files(mut bytes: &[u8]) -> Result<Files, StoreError> {
    let mut files = Files::new();
    while let Some((length, rest)) = bytes.split_first() {
        let (name, rest) = split(rest, usize::from(*length))?;
        let (object, rest) = split(rest, ENCODED_BYTES)?;
        let object = Object::decode(object).ok_or(StoreError::Damaged)?;
        if !is_name(name)
            || files.len() == MOST_FILES
            || files.insert(name.to_vec(), object).is_some()
        {
            return Err(StoreError::Damaged);
        }
        bytes = rest;
    }
    Ok(files)
}

pub fn encode_table<'table>(
    entries: impl Iterator<Item = (u32, &'table Key, &'table Object)>,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (app, key, listing) in entries {
        bytes.extend_from_slice(&app.to_le_bytes());
        bytes.extend_from_slice(key.bytes());
        bytes.extend_from_slice(&listing.encode());
    }
    bytes
}

pub fn decode_table(bytes: &[u8]) -> Result<Vec<TableEntry>, StoreError> {
    let (entries, rest) = bytes.as_chunks::<TABLE_ENTRY_BYTES>();
    if !rest.is_empty() || entries.len() > MOST_APPS {
        return Err(StoreError::Damaged);
    }
    entries.iter().map(|entry| decode_entry(entry)).collect()
}

fn decode_entry(bytes: &[u8]) -> Result<TableEntry, StoreError> {
    let (app, rest) = bytes.split_first_chunk().ok_or(StoreError::Damaged)?;
    let (key, listing) = rest.split_first_chunk().ok_or(StoreError::Damaged)?;
    Ok(TableEntry {
        app: u32::from_le_bytes(*app),
        key: Key::new(*key),
        listing: Object::decode(listing).ok_or(StoreError::Damaged)?,
    })
}

fn split(bytes: &[u8], length: usize) -> Result<(&[u8], &[u8]), StoreError> {
    bytes.split_at_checked(length).ok_or(StoreError::Damaged)
}
