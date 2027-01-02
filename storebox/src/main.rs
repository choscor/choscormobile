#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_store::disk::{Block, Disk, DiskError, Randomness};
use choscormobile_store::seal::Effort;
use choscormobile_store::service::{Reply, Service, Window};
use choscormobile_store::store::Limits;
use choscormobile_store_api::{Answer, Client, WINDOW_BYTES};
use choscormobile_user::disk::Disk as Driver;
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{
    NoAnswer, Received, Slot, create_send_right, drop_right, random_words, receive,
    reply_and_receive, reply_with_right_and_receive, restart, stop,
};
use choscormobile_user::layout::STORE_WINDOWS;
use choscormobile_user::shared::Shared;

const REQUESTS: Slot = Slot(0);
const DISK: Slot = Slot(1);
const DISK_SUPERVISION: Slot = Slot(2);
const WORD_BYTES: usize = 8;
const LIMITS: Limits = Limits {
    blocks_per_app: 2048,
};

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

#[derive(Clone)]
struct DiskProcess;

impl DiskProcess {
    fn check(answer: Result<bool, NoAnswer>) -> Result<(), DiskError> {
        match answer {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(NoAnswer) => {
                stop(DISK_SUPERVISION);
                restart(DISK_SUPERVISION, 0);
            }
        }
        Err(DiskError)
    }
}

impl Disk for DiskProcess {
    fn blocks(&self) -> u32 {
        u32::try_from(Driver(DISK).blocks()).unwrap_or(u32::MAX)
    }

    fn read(&mut self, block: u32, into: &mut Block) -> Result<(), DiskError> {
        let driver = Driver(DISK);
        let first_try = Self::check(driver.read(block.into(), 1));
        first_try.or_else(|_| Self::check(driver.read(block.into(), 1)))?;
        for (word, bytes) in into.as_chunks_mut::<WORD_BYTES>().0.iter_mut().enumerate() {
            *bytes = driver.load_word(0, word).to_le_bytes();
        }
        Ok(())
    }

    fn write(&mut self, block: u32, from: &Block) -> Result<(), DiskError> {
        let mut driver = Driver(DISK);
        for (word, bytes) in from.as_chunks::<WORD_BYTES>().0.iter().enumerate() {
            driver.store_word(0, word, u64::from_le_bytes(*bytes));
        }
        Self::check(driver.write(block.into(), 1))
    }

    fn flush(&mut self) -> Result<(), DiskError> {
        Self::check(Driver(DISK).flush())
    }
}

#[derive(Clone)]
struct KernelRandomness;

impl Randomness for KernelRandomness {
    fn fill(&mut self, bytes: &mut [u8]) {
        for words in bytes.chunks_mut(4 * WORD_BYTES) {
            let fresh = random_words().expect("the kernel had a seed when the store started");
            for (chunk, word) in words.chunks_mut(WORD_BYTES).zip(fresh) {
                chunk.copy_from_slice(&word.to_le_bytes()[..chunk.len()]);
            }
        }
    }
}

struct ClientWindow(Shared);

impl Window for ClientWindow {
    fn copy_out(&self, into: &mut [u8]) {
        self.0.load(into);
    }

    fn copy_in(&mut self, from: &[u8]) {
        self.0.store(0, from);
    }

    fn clear(&mut self, length: usize) {
        self.0.clear(length);
    }
}

fn main(windows: u64) {
    if random_words().is_none() {
        return;
    }
    let mut service = Service::new(DiskProcess, KernelRandomness, Effort::RECOMMENDED, LIMITS);
    let mut request = receive(REQUESTS);
    loop {
        request = if request.status == Status::Completed {
            answer(&mut service, &request, windows)
        } else {
            receive(REQUESTS)
        };
    }
}

fn answer(
    service: &mut Service<DiskProcess, KernelRandomness>,
    request: &Received,
    windows: u64,
) -> Received {
    let client = Client::from_badge(request.badge);
    if u64::from(client.window) >= windows {
        return refuse(Answer::BadRequest);
    }
    let start = STORE_WINDOWS + usize::from(client.window) * WINDOW_BYTES;
    let mut window = ClientWindow(Shared::new(start, WINDOW_BYTES));
    let Reply { words, grant } = service.handle(client, request.message.0, &mut window);
    match grant {
        None => reply_and_receive(REQUESTS, Message(words)),
        Some(granted) if u64::from(granted.window) >= windows => refuse(Answer::BadRequest),
        Some(granted) => match create_send_right(REQUESTS, granted.to_badge()) {
            Some(right) => {
                let next = reply_with_right_and_receive(REQUESTS, Message(words), right);
                drop_right(right);
                next
            }
            None => refuse(Answer::OutOfMemory),
        },
    }
}

fn refuse(answer: Answer) -> Received {
    reply_and_receive(REQUESTS, Message([answer as u64, 0, 0, 0]))
}
