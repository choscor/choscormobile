use alloc::vec::Vec;
use core::mem::take;

use choscormobile_app::{App, AppError, Request};
use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::kernel::{Slot, call, random_words};
use choscormobile_user::layout::{PAGE_SIZE, WINDOW_OF_PAGES};
use choscormobile_user::shared::Shared;
use choscormobile_user::shell::{Ticket, start_pages_afresh};
use choscormobile_webdesk::{Client, Line, WINDOW_BYTES, Words, answer_at_home};

const PAGES: Slot = Slot(5);

const KEEPER: Slot = Slot(3);

struct Webbox {
    ticket: Ticket,
    finished: Shared,
    window: Shared,
}

#[derive(Default)]
pub struct Pages {
    client: Option<Client>,
    answered: Vec<(u32, Vec<Vec<u8>>)>,
}

impl Webbox {
    const fn new(ticket: Ticket) -> Self {
        Self {
            ticket,
            finished: Shared::new(WINDOW_OF_PAGES, size_of::<u64>()),
            window: Shared::new(WINDOW_OF_PAGES + PAGE_SIZE, WINDOW_BYTES),
        }
    }
}

impl Line for Webbox {
    fn start_afresh(&mut self) -> bool {
        start_pages_afresh(KEEPER, self.ticket)
    }

    fn call(&mut self, words: Words) -> Option<Words> {
        let answer = call(PAGES, Message(words));
        (answer.status == Status::Completed).then_some(answer.message.0)
    }

    fn load(&self, into: &mut [u8]) {
        self.window.load(into);
    }

    fn store(&mut self, from: &[u8]) {
        self.window.store(0, from);
    }

    fn load_pixels(&self, into: &mut [u32]) {
        self.window.load_pixels(into);
    }

    fn finished(&self) -> u64 {
        let mut number = [0; size_of::<u64>()];
        self.finished.load(&mut number);
        u64::from_le_bytes(number)
    }
}

impl Pages {
    pub fn add(&mut self, request: Request) {
        if let Some(parts) = answer_at_home(&request.kind, &request.text) {
            self.answered.push((request.number, parts));
            return;
        }
        let client = self.client.get_or_insert_with(|| {
            let [session, number, ..] = random_words().unwrap_or_default();
            Client::new([session, number])
        });
        client.add(request.number, &request.kind, &request.text, request.data);
    }

    pub fn step(&mut self, app: &mut App, ticket: Option<Ticket>) -> Result<bool, AppError> {
        let has_answered = !self.answered.is_empty();
        for (number, parts) in take(&mut self.answered) {
            app.answer_with(number, &parts)?;
        }
        let (Some(client), Some(ticket)) = (&mut self.client, ticket) else {
            return Ok(has_answered);
        };
        let Some(finished) = client.step(&mut Webbox::new(ticket)) else {
            return Ok(has_answered);
        };
        if finished.has_drawn {
            app.show_page(client.canvas())?;
        }
        app.answer_with(finished.asked, &finished.parts)?;
        Ok(true)
    }
}
