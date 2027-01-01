use crate::kernel::{Received, Slot, call, drop_right};
use crate::shared::Shared;
use choscormobile_kcore::system::{Message, Status};
use choscormobile_store_api::Operation;
pub use choscormobile_store_api::{Answer, Client, MOST_DEPOSITED_BYTES, OPEN_WORDS, WINDOW_BYTES};

pub struct StoreService {
    right: Slot,
    window: Shared,
}

impl StoreService {
    pub const fn new(right: Slot, window: usize) -> Self {
        Self {
            right,
            window: Shared::new(window, WINDOW_BYTES),
        }
    }

    pub fn state(&self) -> Result<(), Answer> {
        self.ask(Operation::State, [0; 3]).map(|_| ())
    }

    pub fn read(
        &mut self,
        name: &[u8],
        offset: u64,
        into: &mut [u8],
    ) -> Result<(u64, usize), Answer> {
        let wanted = into.len().min(WINDOW_BYTES);
        self.put(name)?;
        let words = [name.len() as u64, offset, wanted as u64];
        let (length, copied) = self.ask(Operation::Read, words)?;
        let copied = usize::try_from(copied).unwrap_or(0).min(wanted);
        self.window.load(&mut into[..copied]);
        Ok((length, copied))
    }

    pub fn save(&mut self, name: &[u8], contents: &[u8]) -> Result<(), Answer> {
        self.ask(Operation::Start, [0; 3])?;
        for part in contents.chunks(WINDOW_BYTES) {
            self.send(Operation::Append, part)?;
        }
        self.send(Operation::Finish, name)
    }

    pub fn copy(
        &mut self,
        name: &[u8],
        to: &mut Self,
        new_name: &[u8],
        part: &mut [u8],
    ) -> Result<(), Answer> {
        let mut offset = 0;
        to.ask(Operation::Start, [0; 3])?;
        loop {
            let (length, copied) = self.read(name, offset, part)?;
            offset += copied as u64;
            if copied > 0 {
                to.send(Operation::Append, &part[..copied])?;
            }
            if offset >= length {
                return to.send(Operation::Finish, new_name);
            }
            if copied == 0 {
                return Err(Answer::Damaged);
            }
        }
    }

    pub fn remove(&mut self, name: &[u8]) -> Result<(), Answer> {
        self.send(Operation::Remove, name)
    }

    pub fn list(&self, index: u64, name: &mut [u8]) -> Result<(usize, u64), Answer> {
        let (used, length) = self.ask(Operation::List, [index, 0, 0])?;
        let used = usize::try_from(used).unwrap_or(0).min(name.len());
        self.window.load(&mut name[..used]);
        Ok((used, length))
    }

    pub fn deposit(&mut self, contents: &[u8]) -> Result<(), Answer> {
        self.send(Operation::Deposit, contents)
    }

    pub fn read_deposit(&self, index: u64, into: &mut [u8]) -> Result<usize, Answer> {
        let (length, _) = self.ask(Operation::ReadDeposit, [index, 0, 0])?;
        let length = usize::try_from(length).unwrap_or(0).min(into.len());
        self.window.load(&mut into[..length]);
        Ok(length)
    }

    pub fn clear_deposits(&self) -> Result<(), Answer> {
        self.ask(Operation::ClearDeposits, [0; 3]).map(|_| ())
    }

    pub fn create(&mut self, passcode: &[u8]) -> Result<(), Answer> {
        self.send(Operation::Create, passcode)
    }

    pub fn unlock(&mut self, passcode: &[u8]) -> Result<(), Answer> {
        self.send(Operation::Unlock, passcode)
    }

    pub fn wrong_tries(&self) -> Result<u64, Answer> {
        self.ask(Operation::WrongTries, [0; 3])
            .map(|(wrong, _)| wrong)
    }

    pub fn open_word(&self, place: u64) -> Result<u64, Answer> {
        self.ask(Operation::OpenWord, [place, 0, 0])
            .map(|(word, _)| word)
    }

    pub fn keep_open_word(&self, place: u64, word: u64) -> Result<(), Answer> {
        self.ask(Operation::KeepOpenWord, [place, word, 0])
            .map(|_| ())
    }

    pub fn space(&self) -> Result<(u64, u64), Answer> {
        self.ask(Operation::Space, [0; 3])
    }

    pub fn used(&self, app: u32) -> Result<u64, Answer> {
        self.ask(Operation::Used, [app.into(), 0, 0])
            .map(|(used, _)| used)
    }

    pub fn lock(&self) -> Result<(), Answer> {
        self.ask(Operation::Lock, [0; 3]).map(|_| ())
    }

    pub fn change_passcode(&mut self, passcode: &[u8]) -> Result<(), Answer> {
        self.send(Operation::ChangePasscode, passcode)
    }

    pub fn remove_app(&self, app: u32) -> Result<(), Answer> {
        self.ask(Operation::RemoveApp, [app.into(), 0, 0])
            .map(|_| ())
    }

    pub fn erase(&self) -> Result<(), Answer> {
        self.ask(Operation::Erase, [0; 3]).map(|_| ())
    }

    pub fn grant(&self, app: u32, window: u8) -> Result<Slot, Answer> {
        self.grant_with(app, window, false)
    }

    pub fn grant_with_deposits(&self, app: u32, window: u8) -> Result<Slot, Answer> {
        self.grant_with(app, window, true)
    }

    fn grant_with(&self, app: u32, window: u8, deposits: bool) -> Result<Slot, Answer> {
        let words = [app.into(), window.into(), deposits.into()];
        let received = self.call(Operation::Grant, words);
        check(&received)?;
        received.right().ok_or(Answer::OutOfMemory)
    }

    fn put(&mut self, contents: &[u8]) -> Result<(), Answer> {
        if contents.len() > WINDOW_BYTES {
            return Err(Answer::BadRequest);
        }
        self.window.store(0, contents);
        Ok(())
    }

    fn send(&mut self, operation: Operation, contents: &[u8]) -> Result<(), Answer> {
        self.put(contents)?;
        self.ask(operation, [contents.len() as u64, 0, 0])
            .map(|_| ())
    }

    fn ask(&self, operation: Operation, words: [u64; 3]) -> Result<(u64, u64), Answer> {
        let received = self.call(operation, words);
        check(&received)?;
        Ok((received.message.0[1], received.message.0[2]))
    }

    fn call(&self, operation: Operation, [first, second, third]: [u64; 3]) -> Received {
        call(
            self.right,
            Message([operation as u64, first, second, third]),
        )
    }
}

impl Drop for StoreService {
    fn drop(&mut self) {
        drop_right(self.right);
    }
}

fn check(received: &Received) -> Result<(), Answer> {
    if received.status != Status::Completed {
        return Err(Answer::NoReply);
    }
    match Answer::from_number(received.message.0[0]) {
        Some(Answer::Done) => Ok(()),
        Some(refused) => Err(refused),
        None => Err(Answer::NoReply),
    }
}
