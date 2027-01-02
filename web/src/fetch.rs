use crate::{Address, Answer, Damage, Question, Reader, Refused};
use alloc::vec::Vec;

pub const MOST_MOVES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Damaged(Damage),
    MovedToOpenAddress,
    MovedTooOften,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    Wait,
    Connect,
    Answered(Answer),
}

pub struct Fetch {
    address: Address,
    question: Question,
    to_send: Vec<u8>,
    sent: usize,
    reader: Reader,
    moves: usize,
}

impl Fetch {
    #[must_use]
    pub fn new(address: Address, question: Question) -> Self {
        Self {
            to_send: question.to_bytes(&address),
            reader: question.reader(),
            sent: 0,
            moves: 0,
            address,
            question,
        }
    }

    #[must_use]
    pub const fn address(&self) -> &Address {
        &self.address
    }

    #[must_use]
    pub fn to_send(&self) -> &[u8] {
        &self.to_send[self.sent..]
    }

    #[must_use]
    pub const fn held(&self) -> usize {
        self.reader.held()
    }

    pub fn sent(&mut self, count: usize) {
        self.sent = self.to_send.len().min(self.sent.saturating_add(count));
    }

    pub fn receive(&mut self, bytes: &[u8]) -> Result<Next, Problem> {
        if self.reader.receive(bytes).map_err(Problem::Damaged)? {
            self.ended()
        } else {
            Ok(Next::Wait)
        }
    }

    pub fn ended(&mut self) -> Result<Next, Problem> {
        let reader = core::mem::replace(&mut self.reader, self.question.reader());
        let answer = reader.finish().map_err(Problem::Damaged)?;
        let moves_to = match answer.status {
            301 | 302 | 303 | 307 | 308 if !self.question.is_browsing() => answer.field("location"),
            _ => None,
        };
        let Some(target) = moves_to else {
            return Ok(Next::Answered(answer));
        };
        if self.moves == MOST_MOVES {
            return Err(Problem::MovedTooOften);
        }
        let address = self
            .address
            .moved_to(target)
            .map_err(|refused| match refused {
                Refused::NotEncrypted => Problem::MovedToOpenAddress,
                Refused::Malformed => Problem::Damaged(Damage::Malformed),
            })?;
        self.moves += 1;
        if !address.is_same_place(&self.address) {
            self.question.forget_secrets();
        }
        if matches!(answer.status, 301..=303) {
            self.question.only_get();
        }
        self.reader = self.question.reader();
        self.to_send = self.question.to_bytes(&address);
        self.sent = 0;
        self.address = address;
        Ok(Next::Connect)
    }
}
