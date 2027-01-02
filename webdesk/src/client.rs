use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

use choscormobile_ui::Canvas;

use crate::wire::{FRESH, MOST_PIXELS, Request, WINDOW_BYTES, Words, unpair};

const MOST_REPLY_BYTES: usize = 4 << 20;

pub trait Line {
    fn call(&mut self, words: Words) -> Option<Words>;
    fn load(&self, into: &mut [u8]);
    fn store(&mut self, from: &[u8]);
    fn load_pixels(&self, into: &mut [u32]);
    fn finished(&self) -> u64;
}

struct Waiting {
    asked: u32,
    kind_bytes: usize,
    text_bytes: usize,
    words: Vec<u8>,
    data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finished {
    pub asked: u32,
    pub parts: Vec<Vec<u8>>,
    pub has_drawn: bool,
}

pub struct Client {
    session: u64,
    number: u64,
    waiting: VecDeque<Waiting>,
    running: Option<u32>,
    canvas: Canvas,
}

impl Client {
    #[must_use]
    pub fn new(session: u64) -> Self {
        Self {
            session,
            number: 0,
            waiting: VecDeque::new(),
            running: None,
            canvas: Canvas::new(0, 0),
        }
    }

    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn add(&mut self, asked: u32, kind: &str, text: &str, data: Vec<u8>) {
        self.waiting.push_back(Waiting {
            asked,
            kind_bytes: kind.len(),
            text_bytes: text.len(),
            words: [kind, text].concat().into_bytes(),
            data,
        });
    }

    pub fn step(&mut self, line: &mut impl Line) -> Option<Finished> {
        if let Some(asked) = self.running {
            let finished = line.finished();
            if finished != self.number && finished != FRESH {
                return None;
            }
            self.running = None;
            let taken = if finished == FRESH {
                None
            } else {
                self.take(line)
            };
            return Some(ended(asked, taken));
        }
        let next = self.waiting.pop_front()?;
        if self.send(&next, line).is_none() {
            return Some(ended(next.asked, None));
        }
        self.running = Some(next.asked);
        None
    }

    fn ask(&self, request: Request, line: &mut impl Line) -> Option<Words> {
        let words = line.call(request.to_words(self.session))?;
        (words[0] == 1).then_some(words)
    }

    fn send(&mut self, next: &Waiting, line: &mut impl Line) -> Option<()> {
        for part in next
            .words
            .chunks(WINDOW_BYTES)
            .chain(next.data.chunks(WINDOW_BYTES))
        {
            line.store(part);
            self.ask(Request::Put { count: part.len() }, line)?;
        }
        self.number = self.number % (FRESH - 1) + 1;
        let run = Request::Run {
            number: self.number,
            kind_bytes: next.kind_bytes,
            text_bytes: next.text_bytes,
        };
        self.ask(run, line).map(drop)
    }

    fn take(&mut self, line: &mut impl Line) -> Option<(Vec<Vec<u8>>, bool)> {
        let mut reply = Vec::new();
        let size = loop {
            let offset = reply.len();
            let [_, whole, count, size] = self.ask(Request::Take { offset }, line)?;
            let (whole, count) = (usize::try_from(whole).ok()?, usize::try_from(count).ok()?);
            if whole > MOST_REPLY_BYTES || count > WINDOW_BYTES || offset + count > whole {
                return None;
            }
            reply.resize(offset + count, 0);
            line.load(&mut reply[offset..]);
            if reply.len() == whole {
                break size;
            }
            if count == 0 {
                return None;
            }
        };
        let has_drawn = size != 0;
        if has_drawn {
            self.take_picture(unpair(size), line)?;
        }
        Some((parts_of(&reply)?, has_drawn))
    }

    fn take_picture(
        &mut self,
        (width, height): (usize, usize),
        line: &mut impl Line,
    ) -> Option<()> {
        if width.checked_mul(height)? > MOST_PIXELS {
            return None;
        }
        let (width, height) = (i32::try_from(width).ok()?, i32::try_from(height).ok()?);
        let bounds = self.canvas.bounds();
        if (bounds.width(), bounds.height()) != (width, height) {
            self.canvas = Canvas::new(width, height);
        }
        let mut first = 0;
        while first < self.canvas.pixels().len() {
            let [_, count, ..] = self.ask(Request::Pixels { first }, line)?;
            let part = self.canvas.pixels_mut().get_mut(first..)?;
            let expected = part.len().min(WINDOW_BYTES / size_of::<u32>());
            if count != expected as u64 {
                return None;
            }
            line.load_pixels(part.get_mut(..expected)?);
            first += expected;
        }
        for pixel in self.canvas.pixels_mut() {
            *pixel |= 0xFF00_0000;
        }
        Some(())
    }
}

fn ended(asked: u32, taken: Option<(Vec<Vec<u8>>, bool)>) -> Finished {
    let (parts, has_drawn) = taken.unwrap_or_else(|| (vec![b"lost".to_vec()], false));
    Finished {
        asked,
        parts,
        has_drawn,
    }
}

fn parts_of(mut reply: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut parts = Vec::new();
    while !reply.is_empty() {
        let (length, rest) = reply.split_first_chunk()?;
        let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
        let (part, rest) = rest.split_at_checked(length)?;
        parts.push(part.to_vec());
        reply = rest;
    }
    Some(parts)
}
