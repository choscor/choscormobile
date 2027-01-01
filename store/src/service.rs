use crate::deposits::{Deposits, Front, RESERVED_APP};
use crate::disk::BLOCK_BYTES;
use crate::disk::{Disk, Randomness};
use crate::error::StoreError;
use crate::seal::Effort;
use crate::store::{
    FileWriter, Limits, Store, erase, exists, keep_open_word, open_words, wrong_tries,
};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use choscormobile_store_api::{
    Answer, Client, MOST_DEPOSITED_BYTES, OPEN_WORDS, Operation, WINDOW_BYTES,
};
use zeroize::Zeroizing;

pub trait Window {
    fn copy_out(&self, into: &mut [u8]);
    fn copy_in(&mut self, from: &[u8]);
    fn clear(&mut self, length: usize);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reply {
    pub words: [u64; 4],
    pub grant: Option<Client>,
}

impl Reply {
    const fn done(first: u64, second: u64) -> Self {
        Self {
            words: [Answer::Done as u64, first, second, 0],
            grant: None,
        }
    }

    const fn refused(answer: Answer) -> Self {
        Self {
            words: [answer as u64, 0, 0, 0],
            grant: None,
        }
    }
}

const NOTHING: Reply = Reply::done(0, 0);

impl From<StoreError> for Answer {
    fn from(problem: StoreError) -> Self {
        match problem {
            StoreError::Disk | StoreError::MustReopen => Self::DiskFailed,
            StoreError::Damaged => Self::Damaged,
            StoreError::NotFound => Self::NotFound,
            StoreError::DiskFull => Self::DiskFull,
            StoreError::AppFull => Self::AppFull,
            StoreError::BadName => Self::BadName,
            StoreError::WrongPasscode => Self::WrongPasscode,
            StoreError::NoStore => Self::NoStore,
            StoreError::NewerFormat => Self::NewerFormat,
            StoreError::DiskTooSmall => Self::DiskTooSmall,
            StoreError::OutOfMemory => Self::OutOfMemory,
        }
    }
}

pub struct Service<D, R> {
    disk: D,
    random: R,
    effort: Effort,
    limits: Limits,
    store: Option<Store<Front<D>, R>>,
    deposits: Deposits,
    writing: BTreeMap<u8, FileWriter>,
}

impl<D: Disk + Clone, R: Randomness + Clone> Service<D, R> {
    pub const fn new(disk: D, random: R, effort: Effort, limits: Limits) -> Self {
        Self {
            disk,
            random,
            effort,
            limits,
            store: None,
            deposits: Deposits::CLOSED,
            writing: BTreeMap::new(),
        }
    }

    pub fn handle(
        &mut self,
        client: Client,
        [operation, first, second, third]: [u64; 4],
        window: &mut impl Window,
    ) -> Reply {
        let result = match Operation::from_number(operation) {
            None => Err(Answer::BadRequest),
            Some(operation) if operation.needs_manager() => {
                if client.manages {
                    self.manage(operation, [first, second, third], window)
                } else {
                    Err(Answer::NotAllowed)
                }
            }
            Some(operation) if operation.needs_right_to_deposit() => {
                if client.deposits {
                    self.serve_deposits(operation, first, window)
                } else {
                    Err(Answer::NotAllowed)
                }
            }
            Some(operation) => self.serve(client, operation, [first, second, third], window),
        };
        if result == Err(Answer::DiskFailed) {
            self.lock();
        }
        result.unwrap_or_else(Reply::refused)
    }

    fn lock(&mut self) {
        self.writing.clear();
        self.store = None;
        self.deposits.lock();
    }

    fn state(&mut self) -> Result<Reply, Answer> {
        if self.store.is_some() {
            Ok(NOTHING)
        } else if exists(&mut self.disk)? {
            Err(Answer::Locked)
        } else {
            Err(Answer::NoStore)
        }
    }

    fn manage(
        &mut self,
        operation: Operation,
        [first, second, third]: [u64; 3],
        window: &mut impl Window,
    ) -> Result<Reply, Answer> {
        match operation {
            Operation::Create => {
                let passcode = take_passcode(window, first)?;
                if self.store.is_some() || exists(&mut self.disk)? {
                    return Err(Answer::AlreadyExists);
                }
                let (disk, random) = (self.disk.clone(), self.random.clone());
                let front = Front::without_deposits(disk);
                let made = Store::create(front, random, &passcode, self.effort, self.limits)?;
                self.opens(made);
            }
            Operation::Unlock => {
                let passcode = take_passcode(window, first)?;
                self.lock();
                let (disk, random) = (self.disk.clone(), self.random.clone());
                let front = Front::whole(disk);
                let opened = Store::open(front, random, &passcode, self.limits)?;
                self.opens(opened);
            }
            Operation::Lock => self.lock(),
            Operation::ChangePasscode => {
                let passcode = take_passcode(window, first)?;
                let effort = self.effort;
                self.opened()?.change_passcode(&passcode, effort)?;
            }
            Operation::RemoveApp => {
                let app = app_number(first)?;
                self.opened()?.remove_app(app)?;
            }
            Operation::Erase => {
                self.lock();
                self.deposits = Deposits::CLOSED;
                erase(&mut self.disk)?;
            }
            Operation::WrongTries => {
                return Ok(Reply::done(wrong_tries(&mut self.disk)?, 0));
            }
            Operation::OpenWord => {
                let words = open_words(&mut self.disk)?;
                return Ok(Reply::done(words[open_place(first)?], 0));
            }
            Operation::KeepOpenWord => {
                keep_open_word(&mut self.disk, open_place(first)?, second)?;
            }
            Operation::Space => {
                let store = self.opened()?;
                let (free, all) = (store.free_blocks(), store.blocks());
                return Ok(Reply::done(bytes_in(free), bytes_in(all)));
            }
            Operation::Used => {
                let app = app_number(first)?;
                let used = self.opened()?.used_blocks(app);
                return Ok(Reply::done(bytes_in(used), 0));
            }
            Operation::Grant => {
                let app = app_number(first)?;
                let window = u8::try_from(second).map_err(|_| Answer::BadRequest)?;
                return Ok(Reply {
                    grant: Some(Client {
                        app,
                        window,
                        manages: false,
                        deposits: third == 1,
                    }),
                    ..NOTHING
                });
            }
            _ => return Err(Answer::BadRequest),
        }
        Ok(NOTHING)
    }

    fn serve(
        &mut self,
        client: Client,
        operation: Operation,
        [first, second, third]: [u64; 3],
        window: &mut impl Window,
    ) -> Result<Reply, Answer> {
        let app = client.app;
        match operation {
            Operation::State => self.state(),
            Operation::Read => {
                let name = take(window, first)?;
                let mut part = zeroed(length_in_window(third)?)?;
                let store = self.opened()?;
                let length = store.length(app, &name)?;
                let copied = store.read(app, &name, second, &mut part)?;
                window.copy_in(&part[..copied]);
                Ok(Reply::done(length, copied as u64))
            }
            Operation::Start => {
                self.stop_writing(client.window);
                let file = self.opened()?.start_file(app)?;
                self.writing.insert(client.window, file);
                Ok(NOTHING)
            }
            Operation::Append => {
                let part = take(window, first)?;
                let mut file = self.take_writing(client)?;
                match self.opened()?.append(&mut file, &part) {
                    Ok(()) => {
                        self.writing.insert(client.window, file);
                        Ok(NOTHING)
                    }
                    Err(problem) => {
                        self.opened()?.cancel_file(file);
                        Err(problem.into())
                    }
                }
            }
            Operation::Finish => {
                let name = take(window, first)?;
                let file = self.take_writing(client)?;
                self.opened()?.finish_file(file, &name)?;
                Ok(NOTHING)
            }
            Operation::Remove => {
                let name = take(window, first)?;
                self.opened()?.remove(app, &name)?;
                Ok(NOTHING)
            }
            Operation::List => {
                let index = usize::try_from(first).map_err(|_| Answer::NotFound)?;
                let store = self.opened()?;
                let mut files = store.files(app)?;
                let (name, length) = files.nth(index).ok_or(Answer::NotFound)?;
                window.copy_in(name);
                Ok(Reply::done(name.len() as u64, length))
            }
            _ => Err(Answer::BadRequest),
        }
    }

    fn opens(&mut self, mut store: Store<Front<D>, R>) {
        self.deposits = Deposits::open(&mut store, &mut self.disk, &mut self.random);
        self.store = Some(store);
    }

    fn serve_deposits(
        &mut self,
        operation: Operation,
        first: u64,
        window: &mut impl Window,
    ) -> Result<Reply, Answer> {
        match (operation, &mut self.store) {
            (Operation::Deposit, Some(_)) => Err(Answer::BadRequest),
            (Operation::Deposit, None) => {
                if first > MOST_DEPOSITED_BYTES as u64 {
                    return Err(Answer::BadRequest);
                }
                let contents = take(window, first)?;
                self.deposits.add(&mut self.disk, &contents)?;
                Ok(NOTHING)
            }
            (_, None) => Err(Answer::Locked),
            (Operation::ReadDeposit, Some(_)) => {
                let index = u32::try_from(first).map_err(|_| Answer::NotFound)?;
                let contents = self.deposits.read(&mut self.disk, index)?;
                window.copy_in(&contents);
                Ok(Reply::done(contents.len() as u64, 0))
            }
            (_, Some(store)) => {
                self.deposits.clear(store, &mut self.random)?;
                Ok(NOTHING)
            }
        }
    }

    fn opened(&mut self) -> Result<&mut Store<Front<D>, R>, Answer> {
        self.store.as_mut().ok_or(Answer::Locked)
    }

    fn take_writing(&mut self, client: Client) -> Result<FileWriter, Answer> {
        self.opened()?;
        let file = self
            .writing
            .remove(&client.window)
            .ok_or(Answer::BadRequest)?;
        if file.app() == client.app {
            Ok(file)
        } else {
            self.opened()?.cancel_file(file);
            Err(Answer::BadRequest)
        }
    }

    fn stop_writing(&mut self, window: u8) {
        if let (Some(file), Some(store)) = (self.writing.remove(&window), &mut self.store) {
            store.cancel_file(file);
        }
    }
}

fn open_place(number: u64) -> Result<usize, Answer> {
    usize::try_from(number)
        .ok()
        .filter(|place| *place < OPEN_WORDS)
        .ok_or(Answer::BadRequest)
}

fn app_number(number: u64) -> Result<u32, Answer> {
    u32::try_from(number)
        .ok()
        .filter(|app| *app != RESERVED_APP)
        .ok_or(Answer::BadRequest)
}

fn length_in_window(length: u64) -> Result<usize, Answer> {
    usize::try_from(length)
        .ok()
        .filter(|length| *length <= WINDOW_BYTES)
        .ok_or(Answer::BadRequest)
}

fn zeroed(length: usize) -> Result<Zeroizing<Vec<u8>>, Answer> {
    let mut bytes = Zeroizing::new(Vec::new());
    bytes
        .try_reserve_exact(length)
        .map_err(|_| Answer::OutOfMemory)?;
    bytes.resize(length, 0);
    Ok(bytes)
}

fn take(window: &impl Window, length: u64) -> Result<Zeroizing<Vec<u8>>, Answer> {
    let mut bytes = zeroed(length_in_window(length)?)?;
    window.copy_out(&mut bytes);
    Ok(bytes)
}

fn bytes_in(blocks: u32) -> u64 {
    u64::from(blocks) * BLOCK_BYTES as u64
}

fn take_passcode(window: &mut impl Window, length: u64) -> Result<Zeroizing<Vec<u8>>, Answer> {
    let passcode = take(window, length)?;
    window.clear(passcode.len());
    if passcode.is_empty() {
        Err(Answer::BadRequest)
    } else {
        Ok(passcode)
    }
}
