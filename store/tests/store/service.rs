use crate::simulated::{LIMITS, Numbers, QUICK, SharedDisk, pattern};
use choscormobile_store::service::{Reply, Service, Window};
use choscormobile_store_api::{Answer, Client, Operation, WINDOW_BYTES};

pub const MANAGER: Client = Client {
    app: 1,
    window: 0,
    manages: true,
    deposits: false,
};
pub const NOTES: Client = Client {
    app: 7,
    window: 1,
    manages: false,
    deposits: false,
};
const THIEF: Client = Client {
    app: 8,
    window: 2,
    manages: false,
    deposits: false,
};

pub struct Memory(pub Vec<u8>);

impl Window for Memory {
    fn copy_out(&self, into: &mut [u8]) {
        into.copy_from_slice(&self.0[..into.len()]);
    }

    fn copy_in(&mut self, from: &[u8]) {
        self.0[..from.len()].copy_from_slice(from);
    }

    fn clear(&mut self, length: usize) {
        self.0[..length].fill(0);
    }
}

pub struct Phone {
    pub disk: SharedDisk,
    pub service: Service<SharedDisk, Numbers>,
    pub window: Memory,
}

impl Phone {
    pub fn start(disk: SharedDisk) -> Self {
        Self {
            service: Service::new(disk.clone(), Numbers(4), QUICK, LIMITS),
            disk,
            window: Memory(vec![0; WINDOW_BYTES]),
        }
    }

    pub fn with_store() -> Self {
        let mut phone = Self::start(SharedDisk::new(1500));
        assert_eq!(
            phone.send(MANAGER, Operation::Create, b"1234", [0; 2]),
            Ok([0; 2])
        );
        phone
    }

    pub fn send(
        &mut self,
        client: Client,
        operation: Operation,
        input: &[u8],
        rest: [u64; 2],
    ) -> Result<[u64; 2], Answer> {
        self.window.copy_in(input);
        let request = [operation as u64, input.len() as u64, rest[0], rest[1]];
        let reply = self.service.handle(client, request, &mut self.window);
        match Answer::from_number(reply.words[0]).unwrap() {
            Answer::Done => Ok([reply.words[1], reply.words[2]]),
            refused => Err(refused),
        }
    }

    pub fn number(
        &mut self,
        client: Client,
        operation: Operation,
        number: u64,
    ) -> Result<[u64; 2], Answer> {
        let request = [operation as u64, number, 0, 0];
        let reply = self.service.handle(client, request, &mut self.window);
        match Answer::from_number(reply.words[0]).unwrap() {
            Answer::Done => Ok([reply.words[1], reply.words[2]]),
            refused => Err(refused),
        }
    }

    pub fn save(&mut self, client: Client, name: &[u8], contents: &[u8]) -> Result<(), Answer> {
        self.send(client, Operation::Start, b"", [0; 2])?;
        for part in contents.chunks(WINDOW_BYTES) {
            self.send(client, Operation::Append, part, [0; 2])?;
        }
        self.send(client, Operation::Finish, name, [0; 2])
            .map(|_| ())
    }

    pub fn load(&mut self, client: Client, name: &[u8]) -> Result<Vec<u8>, Answer> {
        let mut contents = Vec::new();
        loop {
            let wanted = [contents.len() as u64, WINDOW_BYTES as u64];
            let [length, copied] = self.send(client, Operation::Read, name, wanted)?;
            contents.extend_from_slice(&self.window.0[..usize::try_from(copied).unwrap()]);
            if contents.len() as u64 == length {
                return Ok(contents);
            }
        }
    }
}

#[test]
fn an_app_saves_and_loads_through_its_window_after_a_restart() {
    let mut phone = Phone::with_store();
    let large = pattern(1, 300_000);
    phone.save(NOTES, b"large", &large).unwrap();
    phone.save(NOTES, b"small", b"hello").unwrap();
    let mut phone = Phone::start(phone.disk);
    assert_eq!(
        phone.number(NOTES, Operation::State, 0),
        Err(Answer::Locked)
    );
    assert_eq!(phone.load(NOTES, b"small"), Err(Answer::Locked));
    assert_eq!(
        phone.send(MANAGER, Operation::Unlock, b"1235", [0; 2]),
        Err(Answer::WrongPasscode)
    );
    assert_eq!(phone.number(MANAGER, Operation::WrongTries, 0), Ok([1, 0]));
    phone
        .send(MANAGER, Operation::Unlock, b"1234", [0; 2])
        .unwrap();
    assert!(
        phone.window.0[..4] == [0; 4],
        "the passcode was left behind"
    );
    assert_eq!(phone.number(NOTES, Operation::State, 0), Ok([0, 0]));
    assert_eq!(phone.load(NOTES, b"large").unwrap(), large);
    assert_eq!(phone.load(NOTES, b"small").unwrap(), b"hello");
    assert_eq!(phone.number(NOTES, Operation::List, 1), Ok([5, 5]));
    assert_eq!(phone.window.0[..5], *b"small");
    assert_eq!(
        phone.number(NOTES, Operation::List, 2),
        Err(Answer::NotFound)
    );
    phone
        .send(NOTES, Operation::Remove, b"small", [0; 2])
        .unwrap();
    assert_eq!(phone.load(NOTES, b"small"), Err(Answer::NotFound));
}

#[test]
fn the_space_an_app_uses_is_counted_and_freed() {
    let mut phone = Phone::with_store();
    let space = |phone: &mut Phone| phone.number(MANAGER, Operation::Space, 0).unwrap();
    let [free, all] = space(&mut phone);
    assert!(0 < free && free < all);
    let app = u64::from(NOTES.app);
    assert_eq!(phone.number(MANAGER, Operation::Used, app), Ok([0, 0]));
    phone.save(NOTES, b"note", &pattern(3, 100_000)).unwrap();
    let [used, _] = phone.number(MANAGER, Operation::Used, app).unwrap();
    assert!((100_000..120_000).contains(&used), "{used}");
    let [left, same] = space(&mut phone);
    assert!(left + used <= free && same == all);
    phone.number(MANAGER, Operation::RemoveApp, app).unwrap();
    assert_eq!(phone.number(MANAGER, Operation::Used, app), Ok([0, 0]));
    assert!(space(&mut phone)[0] > left);
    phone.number(MANAGER, Operation::Lock, 0).unwrap();
    for operation in [Operation::Space, Operation::Used] {
        assert_eq!(phone.number(MANAGER, operation, app), Err(Answer::Locked));
    }
}

#[test]
fn an_app_reaches_only_its_own_files() {
    let mut phone = Phone::with_store();
    phone.save(NOTES, b"secret", b"mine").unwrap();
    assert_eq!(phone.load(THIEF, b"secret"), Err(Answer::NotFound));
    assert_eq!(
        phone.number(THIEF, Operation::List, 0),
        Err(Answer::NotFound)
    );
    assert_eq!(
        phone.send(THIEF, Operation::Remove, b"secret", [0; 2]),
        Err(Answer::NotFound)
    );
    for operation in Operation::ALL {
        if operation.needs_manager() || operation.needs_right_to_deposit() {
            assert_eq!(
                phone.number(THIEF, operation, 7),
                Err(Answer::NotAllowed),
                "{operation:?}"
            );
        }
    }
    phone.send(NOTES, Operation::Start, b"", [0; 2]).unwrap();
    let same_window = Client {
        window: NOTES.window,
        ..THIEF
    };
    assert_eq!(
        phone.send(same_window, Operation::Append, b"x", [0; 2]),
        Err(Answer::BadRequest)
    );
    assert_eq!(phone.load(NOTES, b"secret").unwrap(), b"mine");
}

#[test]
fn a_right_for_an_app_never_manages() {
    let mut phone = Phone::with_store();
    let grant = |phone: &mut Phone, app, window| {
        let request = [Operation::Grant as u64, app, window, 0];
        phone
            .service
            .handle(MANAGER, request, &mut phone.window)
            .grant
    };
    let granted = grant(&mut phone, 7, 1).unwrap();
    assert_eq!(granted, NOTES);
    assert_eq!(Client::from_badge(granted.to_badge()), granted);
    assert_eq!(Client::from_badge(MANAGER.to_badge()), MANAGER);
    for (app, window) in [
        (1 << 32, 0),
        (u64::from(u32::MAX), 0),
        (1, 256),
        (u64::MAX, u64::MAX),
    ] {
        assert_eq!(grant(&mut phone, app, window), None);
    }
}

#[test]
fn an_existing_store_is_replaced_only_after_erasing() {
    let mut phone = Phone::with_store();
    phone.save(NOTES, b"a", b"b").unwrap();
    for _ in 0..2 {
        assert_eq!(
            phone.send(MANAGER, Operation::Create, b"new", [0; 2]),
            Err(Answer::AlreadyExists)
        );
        phone.number(MANAGER, Operation::Lock, 0).unwrap();
    }
    phone.number(MANAGER, Operation::Erase, 0).unwrap();
    assert_eq!(
        phone.number(NOTES, Operation::State, 0),
        Err(Answer::NoStore)
    );
    phone
        .send(MANAGER, Operation::Create, b"new", [0; 2])
        .unwrap();
    assert_eq!(phone.load(NOTES, b"a"), Err(Answer::NotFound));
}

#[test]
fn a_disk_error_locks_the_store_until_it_is_opened_again() {
    let mut phone = Phone::with_store();
    phone.save(NOTES, b"a", b"before").unwrap();
    let now = phone.disk.0.borrow().operations;
    phone.disk.0.borrow_mut().fails_from = now + 2;
    assert_eq!(phone.save(NOTES, b"a", b"after"), Err(Answer::DiskFailed));
    phone.disk.0.borrow_mut().fails_from = usize::MAX;
    assert_eq!(phone.load(NOTES, b"a"), Err(Answer::Locked));
    phone
        .send(MANAGER, Operation::Unlock, b"1234", [0; 2])
        .unwrap();
    assert_eq!(phone.load(NOTES, b"a").unwrap(), b"before");
}

#[test]
fn any_request_gets_an_answer() {
    let mut phone = Phone::with_store();
    let mut numbers = Numbers(8);
    let mut answers = std::collections::BTreeSet::new();
    for _ in 0..20_000 {
        let client = [MANAGER, NOTES, THIEF][numbers.below(3)];
        let mut word = || match numbers.below(6) {
            0 => numbers.next(),
            1 => WINDOW_BYTES as u64 + 1,
            2 => WINDOW_BYTES as u64,
            _ => numbers.below(30) as u64,
        };
        let request = [word(), word(), word(), word()];
        let Reply { words, .. } = phone.service.handle(client, request, &mut phone.window);
        answers.insert(words[0]);
        assert!(Answer::from_number(words[0]).is_some());
    }
    assert!(answers.len() >= 8, "{answers:?}");
}
