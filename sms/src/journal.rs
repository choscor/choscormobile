use crate::address::Address;
use crate::outbox::{SENDING_BYTES, Sending};
use crate::reader::Reader;
use crate::service::{Records, Sent};
use crate::transfer::Encoded;
use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;

const ARRIVED: &str = "in-";
const SENT: &str = "out-";
const TAKEN: &str = "taken";
const ARRIVED_NOTE: u8 = 1;
const PROGRESS_NOTE: u8 = 2;

pub trait Files {
    fn names(&mut self) -> Option<Vec<String>>;
    fn load(&mut self, name: &str) -> Option<Vec<u8>>;
    #[must_use]
    fn save(&mut self, name: &str, contents: &[u8]) -> bool;
    fn remove(&mut self, name: &str);
    #[must_use]
    fn deposit(&mut self, contents: &[u8]) -> bool;
    fn deposits(&mut self) -> Option<Vec<Vec<u8>>>;
    #[must_use]
    fn clear_deposits(&mut self) -> bool;
}

#[derive(Debug)]
pub struct Journal<'a, F> {
    files: &'a mut F,
    is_locked: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Loaded {
    pub arrived: Vec<(u32, Encoded)>,
    pub taken: Vec<u32>,
    pub first_unused: u32,
    pub sent: Vec<Sent>,
}

enum Note {
    Arrived(Encoded),
    Progress(u32, Sending),
}

impl Note {
    fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        match self {
            Self::Arrived(message) => {
                bytes.push(ARRIVED_NOTE);
                bytes.extend_from_slice(message.octets());
            }
            Self::Progress(number, sending) => {
                bytes.push(PROGRESS_NOTE);
                bytes.extend_from_slice(&number.to_le_bytes());
                bytes.extend_from_slice(&sending.to_bytes());
            }
        }
        bytes
    }

    fn from_bytes(bytes: &[u8], sent: &[Sent]) -> Option<Self> {
        let mut reader = Reader(bytes);
        match reader.octet()? {
            ARRIVED_NOTE => Encoded::from_octets(reader.0).map(Self::Arrived),
            PROGRESS_NOTE => {
                let number = u32::from_le_bytes(reader.array()?);
                let known = sent.iter().find(|sent| sent.number == number)?;
                Sending::from_bytes(known.to, &reader.array()?)
                    .map(|sending| Self::Progress(number, sending))
            }
            _ => None,
        }
    }
}

impl Sent {
    fn to_bytes(&self) -> Vec<u8> {
        let to = self.to.to_string();
        let mut bytes = self.sending.to_bytes().to_vec();
        bytes.push(u8::try_from(to.len()).unwrap_or(0));
        bytes.extend_from_slice(to.as_bytes());
        bytes.extend_from_slice(self.text.as_bytes());
        bytes
    }

    fn from_bytes(number: u32, bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let sending: [u8; SENDING_BYTES] = reader.array()?;
        let length = reader.octet()?;
        let to = str::from_utf8(reader.octets(length.into())?).ok()?;
        let to = Address::parse(to)?;
        Some(Self {
            number,
            to,
            text: str::from_utf8(reader.0).ok()?.to_owned(),
            sending: Sending::from_bytes(to, &sending)?,
        })
    }
}

fn numbered(kind: &str, number: u32) -> String {
    format!("{kind}{number:08x}")
}

fn number_in(name: &str, kind: &str) -> Option<u32> {
    u32::from_str_radix(name.strip_prefix(kind)?, 16).ok()
}

impl<'a, F: Files> Journal<'a, F> {
    pub const fn new(files: &'a mut F, is_locked: bool) -> Self {
        Self { files, is_locked }
    }

    pub fn unlock(&mut self) -> Option<Loaded> {
        let mut loaded = self.load_files()?;
        let deposits = self.files.deposits()?;
        for deposit in &deposits {
            match Note::from_bytes(deposit, &loaded.sent) {
                Some(Note::Arrived(message)) => {
                    let record = loaded.first_unused;
                    if !self.save_arrived(record, &message) {
                        return None;
                    }
                    loaded.arrived.push((record, message));
                    loaded.first_unused = record + 1;
                }
                Some(Note::Progress(number, sending)) => {
                    for sent in &mut loaded.sent {
                        if sent.number == number {
                            sent.sending = sending;
                            if !self.save_sent(sent) {
                                return None;
                            }
                        }
                    }
                }
                None => {}
            }
        }
        if !deposits.is_empty() && !self.files.clear_deposits() {
            return None;
        }
        self.is_locked = false;
        Some(loaded)
    }

    fn load_files(&mut self) -> Option<Loaded> {
        let mut loaded = Loaded::default();
        for name in self.files.names()? {
            let bytes = self.files.load(&name)?;
            if name == TAKEN {
                let mut numbers = bytes
                    .as_chunks()
                    .0
                    .iter()
                    .map(|number| u32::from_le_bytes(*number));
                loaded.first_unused = loaded.first_unused.max(numbers.next().unwrap_or(0));
                loaded.taken = numbers.collect();
            } else if let Some(record) = number_in(&name, ARRIVED) {
                loaded.first_unused = loaded.first_unused.max(record.checked_add(1)?);
                if let Some(message) = Encoded::from_octets(&bytes) {
                    loaded.arrived.push((record, message));
                }
            } else if let Some(number) = number_in(&name, SENT)
                && let Some(sent) = Sent::from_bytes(number, &bytes)
            {
                loaded.sent.push(sent);
            }
        }
        loaded.arrived.sort_by_key(|(record, _)| *record);
        Some(loaded)
    }

    fn save_arrived(&mut self, record: u32, message: &Encoded) -> bool {
        self.files
            .save(&numbered(ARRIVED, record), message.octets())
    }

    fn save_sent(&mut self, sent: &Sent) -> bool {
        self.files
            .save(&numbered(SENT, sent.number), &sent.to_bytes())
    }
}

impl<F: Files> Records for Journal<'_, F> {
    fn keep_arrived(&mut self, record: u32, message: &Encoded) -> bool {
        if self.is_locked {
            self.files.deposit(&Note::Arrived(*message).to_bytes())
        } else {
            self.save_arrived(record, message)
        }
    }

    fn drop_arrived(&mut self, record: u32) {
        self.files.remove(&numbered(ARRIVED, record));
    }

    fn keep_taken(&mut self, taken: &[u32], first_unused: u32) -> bool {
        let numbers = [&[first_unused], taken].concat();
        let bytes: Vec<u8> = numbers
            .iter()
            .flat_map(|number| number.to_le_bytes())
            .collect();
        self.files.save(TAKEN, &bytes)
    }

    fn keep_sent(&mut self, sent: &Sent) -> bool {
        if self.is_locked {
            let note = Note::Progress(sent.number, sent.sending);
            self.files.deposit(&note.to_bytes())
        } else {
            self.save_sent(sent)
        }
    }

    fn drop_sent(&mut self, number: u32) {
        self.files.remove(&numbered(SENT, number));
    }
}
