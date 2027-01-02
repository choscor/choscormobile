use alloc::vec::Vec;

use crate::desk::{Desk, Moment, Order};
use crate::wire::{FRESH, MOST_ORDER_BYTES, Request, WINDOW_BYTES, Words, pair};

const NOT_DONE: Words = [0; 4];
const DONE: Words = [1, 0, 0, 0];

pub trait Window {
    fn load(&self, into: &mut [u8]);
    fn store(&mut self, from: &[u8]);
    fn store_pixels(&mut self, from: &[u32]);
    fn finished(&mut self, number: u64);
}

#[derive(Clone, Copy)]
struct Run {
    number: u64,
    kind_bytes: usize,
    text_bytes: usize,
}

pub struct Counter {
    scale: f32,
    client: Option<(u64, u64)>,
    desk: Desk,
    incoming: Vec<u8>,
    run: Option<Run>,
    outgoing: Vec<u8>,
    has_drawn: bool,
}

impl Counter {
    #[must_use]
    pub fn new(scale: f32) -> Self {
        Self {
            scale,
            client: None,
            desk: Desk::new(scale),
            incoming: Vec::new(),
            run: None,
            outgoing: Vec::new(),
            has_drawn: false,
        }
    }

    pub fn answer(&mut self, client: u64, words: Words, window: &mut impl Window) -> Words {
        self.try_to_answer(client, words, window)
            .unwrap_or(NOT_DONE)
    }

    fn try_to_answer(
        &mut self,
        client: u64,
        words: Words,
        window: &mut impl Window,
    ) -> Option<Words> {
        let (request, session) = Request::from_words(words)?;
        if self.client != Some((client, session)) {
            if !matches!(request, Request::Put { .. }) {
                return None;
            }
            *self = Self::new(self.scale);
            self.client = Some((client, session));
        }
        match request {
            Request::Put { count } => {
                let before = self.incoming.len();
                if count > WINDOW_BYTES || before + count > MOST_ORDER_BYTES {
                    self.incoming = Vec::new();
                    return None;
                }
                self.incoming.resize(before + count, 0);
                window.load(&mut self.incoming[before..]);
                Some(DONE)
            }
            Request::Run {
                number,
                kind_bytes,
                text_bytes,
            } => {
                if number == 0 || number == FRESH || self.run.is_some() {
                    return None;
                }
                window.finished(0);
                self.run = Some(Run {
                    number,
                    kind_bytes,
                    text_bytes,
                });
                Some(DONE)
            }
            Request::Take { offset } => {
                let rest = self.outgoing.get(offset..)?;
                let part = &rest[..rest.len().min(WINDOW_BYTES)];
                window.store(part);
                let bounds = self.desk.canvas().bounds();
                let length = |side: i32| usize::try_from(side).unwrap_or(0);
                let size = if self.has_drawn {
                    pair(length(bounds.width()), length(bounds.height()))
                } else {
                    0
                };
                Some([1, self.outgoing.len() as u64, part.len() as u64, size])
            }
            Request::Pixels { first } => {
                let rest = self.desk.canvas().pixels().get(first..)?;
                let part = &rest[..rest.len().min(WINDOW_BYTES / size_of::<u32>())];
                window.store_pixels(part);
                Some([1, part.len() as u64, 0, 0])
            }
        }
    }

    #[must_use]
    pub fn client_to_serve(&self) -> Option<u64> {
        let (client, _) = self.client?;
        self.run.is_some().then_some(client)
    }

    pub fn work(&mut self, moment: Moment, window: &mut impl Window) {
        let Some(run) = self.run.take() else {
            return;
        };
        let incoming = core::mem::take(&mut self.incoming);
        self.outgoing = Vec::new();
        self.has_drawn = false;
        if let Some(order) = read(&incoming, run, moment)
            && let Some(reply) = self.desk.answer(&order)
        {
            self.has_drawn = reply.has_drawn;
            for part in reply.parts {
                let length = u32::try_from(part.len()).unwrap_or(0);
                self.outgoing.extend(length.to_le_bytes());
                self.outgoing.extend(part);
            }
        }
        window.finished(run.number);
    }
}

fn read(incoming: &[u8], run: Run, moment: Moment) -> Option<Order<'_>> {
    let (kind, rest) = incoming.split_at_checked(run.kind_bytes)?;
    let (text, data) = rest.split_at_checked(run.text_bytes)?;
    Some(Order {
        kind: str::from_utf8(kind).ok()?,
        text: str::from_utf8(text).ok()?,
        data,
        moment,
    })
}
