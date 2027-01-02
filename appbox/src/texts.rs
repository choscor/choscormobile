use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_app::{ArrivedText, Texts};
use choscormobile_kcore::system::{Message, Status};
use choscormobile_sms::client::{
    Request, WRITTEN_PER_REQUEST, heading_from, is_done, sent_from, state_from,
};
use choscormobile_sms::outbox::State;
use choscormobile_user::kernel::{Slot, call_within, drop_right};
use choscormobile_user::texts::claim_texts;
use core::cell::Cell;

const WORD: usize = size_of::<u64>();
const PATIENCE_IN_SECONDS: u64 = 15;

pub struct TextService {
    right: Slot,
    pub has_changed: bool,
    is_silent: Cell<bool>,
}

impl TextService {
    pub fn claim(keeper: Slot, ticket: u64) -> Option<Self> {
        claim_texts(keeper, ticket).map(|right| Self {
            right,
            has_changed: true,
            is_silent: Cell::new(false),
        })
    }

    fn ask(&self, request: Request) -> Option<[u64; 4]> {
        if self.is_silent.get() {
            return None;
        }
        let request = Message(request.to_words());
        let answer = call_within(PATIENCE_IN_SECONDS, self.right, request);
        self.is_silent.set(answer.status == Status::DeadlinePassed);
        (answer.status == Status::Completed).then_some(answer.message.0)
    }
}

impl Drop for TextService {
    fn drop(&mut self) {
        drop_right(self.right);
    }
}

impl Texts for TextService {
    fn send(&mut self, number: &str, text: &str) -> Option<u32> {
        let all = [number.as_bytes(), text.as_bytes()].concat();
        for (place, chunk) in (0..).zip(all.chunks(WRITTEN_PER_REQUEST)) {
            let mut part = [0; 2];
            for (word, bytes) in part.iter_mut().zip(chunk.chunks(WORD)) {
                let mut whole = [0; WORD];
                whole[..bytes.len()].copy_from_slice(bytes);
                *word = u64::from_le_bytes(whole);
            }
            self.ask(Request::Write { place, part })
                .filter(|answer| is_done(*answer))?;
        }
        sent_from(self.ask(Request::Send {
            number_bytes: number.len() as u64,
            all_bytes: all.len() as u64,
        })?)
    }

    fn state(&mut self, sent: u32) -> Option<&'static str> {
        state_from(self.ask(Request::State(sent))?).map(State::name)
    }

    fn next(&mut self) -> Option<ArrivedText> {
        let heading = heading_from(self.ask(Request::Next)?)?;
        let mut bytes = Vec::new();
        while bytes.len() < heading.length {
            let offset = bytes.len() as u64;
            let [left, words @ ..] = self.ask(Request::Read { offset })?;
            if left != (heading.length - bytes.len()) as u64 {
                return None;
            }
            bytes.extend(words.into_iter().flat_map(u64::to_le_bytes));
        }
        bytes.truncate(heading.length);
        let whole = String::from_utf8(bytes).ok()?;
        let (from, text) = whole.split_once('\n')?;
        Some(ArrivedText {
            key: heading.key,
            from: from.into(),
            unix_seconds: heading.unix_seconds,
            text: text.into(),
            is_whole: heading.is_whole,
        })
    }

    fn keep(&mut self, key: u32) -> bool {
        self.ask(Request::Keep(key)).is_some_and(is_done)
    }
}
