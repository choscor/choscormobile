use crate::WINDOW_BYTES;
use choscormobile_internet::lines::Problem;
use choscormobile_internet::places::Ticket;
use choscormobile_kcore::system::{Message, Status};
use choscormobile_tls::lines::{Pass, Read, State};
use choscormobile_tls::wire::{
    LONGEST_HOST, Permission, Request, Words, count_from_words, opened_from_words, read_from_words,
    state_from_words,
};
use choscormobile_user::kernel::{Slot, call, call_within};
use choscormobile_user::shared::Shared;
use core::cell::Cell;

const PATIENCE_IN_SECONDS: u64 = 15;

pub struct Internet {
    endpoint: Slot,
    window: Shared,
    pass: Pass,
    is_silent: Cell<bool>,
}

pub struct Permissions(pub Slot);

impl Permissions {
    #[must_use]
    pub fn set(&self, permission: Permission) -> bool {
        let answer = call(self.0, Message(permission.to_words()));
        answer.status == Status::Completed && count_from_words(answer.message.0).is_some()
    }
}

impl Internet {
    #[must_use]
    pub const fn new(endpoint: Slot, window: usize, pass: Pass) -> Self {
        Self {
            endpoint,
            pass,
            is_silent: Cell::new(false),
            window: Shared::new(window, WINDOW_BYTES),
        }
    }

    pub fn open(&mut self, host: &str, port: u16) -> Result<Ticket, Problem> {
        if host.len() > LONGEST_HOST {
            return Err(Problem::NoSuchName);
        }
        self.window.store(0, host.as_bytes());
        let host_bytes = host.len();
        self.ask(Request::Open { port, host_bytes })
            .and_then(opened_from_words)
            .unwrap_or(Err(Problem::NoNetwork))
    }

    #[must_use]
    pub fn state(&self, line: Ticket) -> Option<State> {
        self.ask(Request::State { line }).and_then(state_from_words)
    }

    pub fn write(&mut self, line: Ticket, bytes: &[u8]) -> Option<usize> {
        let count = bytes.len().min(WINDOW_BYTES);
        self.window.store(0, &bytes[..count]);
        self.ask(Request::Write { line, count })
            .and_then(count_from_words)
            .filter(|taken| *taken <= count)
    }

    pub fn read(&mut self, line: Ticket, into: &mut [u8]) -> Option<Read> {
        let room = into.len().min(WINDOW_BYTES);
        let read = self
            .ask(Request::Read { line, room })
            .and_then(read_from_words)?;
        if let Read::Bytes(count) = read {
            self.window.load(into.get_mut(..count)?);
        }
        Some(read)
    }

    pub fn finish(&mut self, line: Ticket) {
        self.ask(Request::Finish { line });
    }

    pub fn close(&mut self, line: Ticket) {
        self.ask(Request::Close { line });
    }

    pub fn close_all(&mut self) {
        self.ask(Request::CloseAll);
    }

    fn ask(&self, request: Request) -> Option<Words> {
        if self.is_silent.get() {
            return None;
        }
        let request = Message(request.to_words(self.pass));
        let answer = call_within(PATIENCE_IN_SECONDS, self.endpoint, request);
        self.is_silent.set(answer.status == Status::DeadlinePassed);
        (answer.status == Status::Completed).then_some(answer.message.0)
    }
}
