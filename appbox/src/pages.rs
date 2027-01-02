use choscormobile_app::{App, AppError, Request};
use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::kernel::{Slot, call, random_words};
use choscormobile_user::layout::{PAGE_SIZE, WINDOW_OF_PAGES};
use choscormobile_user::shared::Shared;
use choscormobile_webdesk::{Client, Line, WINDOW_BYTES, Words};

const PAGES: Slot = Slot(5);

struct Webbox {
    finished: Shared,
    window: Shared,
}

#[derive(Default)]
pub struct Pages(Option<Client>);

impl Webbox {
    const fn new() -> Self {
        Self {
            finished: Shared::new(WINDOW_OF_PAGES, size_of::<u64>()),
            window: Shared::new(WINDOW_OF_PAGES + PAGE_SIZE, WINDOW_BYTES),
        }
    }
}

impl Line for Webbox {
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
        let client = self.0.get_or_insert_with(|| {
            let [session, ..] = random_words().unwrap_or_default();
            Client::new(session)
        });
        client.add(request.number, &request.kind, &request.text, request.data);
    }

    pub fn step(&mut self, app: &mut App) -> Result<bool, AppError> {
        let Some(client) = &mut self.0 else {
            return Ok(false);
        };
        let Some(finished) = client.step(&mut Webbox::new()) else {
            return Ok(false);
        };
        if finished.has_drawn {
            app.show_page(client.canvas())?;
        }
        app.answer_with(finished.asked, &finished.parts)?;
        Ok(true)
    }
}
