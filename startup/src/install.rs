use crate::{BYTES_BEFORE_NUMBERS, BYTES_BEFORE_SYSTEM, CONTEXT, Claim, Maker, START};
use alloc::vec::Vec;
use choscormobile_signature::Check;
use choscormobile_slots::chip::{Chip, WORD};
use choscormobile_slots::layout::{BYTES_OF_SLOT, ERASED_TOGETHER};
use choscormobile_slots::running::Running;

const PIECE: usize = 4096;
const _: () = assert!(ERASED_TOGETHER.is_multiple_of(PIECE) && BYTES_BEFORE_NUMBERS > PIECE);

pub const MOST_SYSTEM_BYTES: usize = 14 << 20;
const _: () = assert!(BYTES_BEFORE_SYSTEM + MOST_SYSTEM_BYTES <= BYTES_OF_SLOT);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NotASystem,
    TooLarge,
    NotNewer,
    Changed,
    BadChip,
}

pub struct Install<C> {
    marks: C,
    system: C,
    maker: Maker,
    running: Running,
    start: Vec<u8>,
    piece: Vec<u8>,
    written: usize,
    accepted: Option<(Claim, Check)>,
}

impl<C: Chip> Install<C> {
    pub const fn new(marks: C, system: C, maker: Maker, running: Running) -> Self {
        Self {
            marks,
            system,
            maker,
            running,
            start: Vec::new(),
            piece: Vec::new(),
            written: 0,
            accepted: None,
        }
    }

    pub fn add(&mut self, mut part: &[u8]) -> Result<(), Problem> {
        if self.accepted.is_none() {
            let missing = BYTES_BEFORE_SYSTEM - self.start.len();
            let (first, rest) = part.split_at(missing.min(part.len()));
            self.start.extend_from_slice(first);
            part = rest;
            if self.start.len() < BYTES_BEFORE_SYSTEM {
                return Ok(());
            }
            self.accept()?;
            let start = self.start.clone();
            self.keep(&start)?;
        }
        if let Some((claim, check)) = &mut self.accepted {
            if (self.written + self.piece.len() + part.len()) as u64 > claim.image_bytes() {
                return Err(Problem::Changed);
            }
            check.add(part);
        }
        self.keep(part)
    }

    pub fn finish(mut self) -> Result<Claim, Problem> {
        let (claim, check) = self.accepted.take().ok_or(Problem::NotASystem)?;
        let signature = &self.start[START.len()..BYTES_BEFORE_NUMBERS];
        let length = (self.written + self.piece.len()) as u64;
        if length != claim.image_bytes() || !check.finish(signature) {
            return Err(Problem::Changed);
        }
        if !self.piece.is_empty() {
            self.write_piece()?;
        }
        let [first, second] = first_words(&self.start);
        self.system.write(WORD, &[second]);
        self.system.write(0, &[first]);
        let is_written = [first, second] == [0, 1].map(|word| self.system.read(word));
        is_written.then_some(claim).ok_or(Problem::BadChip)
    }

    fn accept(&mut self) -> Result<(), Problem> {
        let claim = Claim::read(&self.start).ok_or(Problem::NotASystem)?;
        if claim.image_bytes() > (BYTES_BEFORE_SYSTEM + MOST_SYSTEM_BYTES) as u64 {
            return Err(Problem::TooLarge);
        }
        if claim.version <= self.running.version || claim.age < u32::from(self.running.age) {
            return Err(Problem::NotNewer);
        }
        let (before, numbers) = self.start.split_at(BYTES_BEFORE_NUMBERS);
        let mut check = self
            .maker
            .check(CONTEXT, &before[START.len()..])
            .ok_or(Problem::NotASystem)?;
        check.add(numbers);
        self.system.clear(0, 0);
        self.marks.erase(0);
        self.accepted = Some((claim, check));
        Ok(())
    }

    fn keep(&mut self, mut part: &[u8]) -> Result<(), Problem> {
        while !part.is_empty() {
            let (first, rest) = part.split_at(part.len().min(PIECE - self.piece.len()));
            self.piece.extend_from_slice(first);
            part = rest;
            if self.piece.len() == PIECE {
                self.write_piece()?;
            }
        }
        Ok(())
    }

    fn write_piece(&mut self) -> Result<(), Problem> {
        let length = self.piece.len();
        self.piece.resize(length.next_multiple_of(WORD), u8::MAX);
        let mut words: Vec<_> = (self.piece.as_chunks().0.iter())
            .map(|word| u32::from_le_bytes(*word))
            .collect();
        if self.written == 0 {
            words[..START.len() / WORD].fill(u32::MAX);
        }
        if self.written.is_multiple_of(ERASED_TOGETHER) {
            self.system.erase(self.written);
        }
        self.system.write(self.written, &words);
        let first = self.written / WORD;
        let is_written = (first..)
            .zip(&words)
            .all(|(place, word)| self.system.read(place) == *word);
        self.written += length;
        self.piece.clear();
        is_written.then_some(()).ok_or(Problem::BadChip)
    }
}

fn first_words(start: &[u8]) -> [u32; START.len() / WORD] {
    let words = start.as_chunks().0;
    [0, 1].map(|word| u32::from_le_bytes(words[word]))
}
