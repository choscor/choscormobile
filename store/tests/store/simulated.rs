use choscormobile_store::disk::{BLOCK_BYTES, Block, Disk, DiskError, Randomness};
use choscormobile_store::error::StoreError;
use choscormobile_store::seal::Effort;
use choscormobile_store::store::{Limits, Store};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub const SECTOR_BYTES: usize = 512;
pub const SECTORS: usize = BLOCK_BYTES / SECTOR_BYTES;
pub const PASSCODE: &[u8] = b"correct horse";
pub const QUICK: Effort = Effort {
    memory_kib: 8,
    passes: 1,
};
pub const LIMITS: Limits = Limits {
    blocks_per_app: 4096,
};

pub type TestStore = Store<SharedDisk, Numbers>;
pub type Contents = BTreeMap<(u32, Vec<u8>), Vec<u8>>;

#[derive(Clone)]
pub struct Numbers(pub u64);

impl Numbers {
    pub const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % limit as u64).unwrap()
    }
}

impl Randomness for Numbers {
    fn fill(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(8) {
            chunk.copy_from_slice(&self.next().to_le_bytes()[..chunk.len()]);
        }
    }
}

#[derive(Clone)]
pub struct Medium {
    pub durable: Vec<Block>,
    pub waiting: Vec<(u32, Block)>,
    pub operations: usize,
    pub fails_from: usize,
    pub fails_until: usize,
    pub writes_of: Vec<u32>,
}

impl Medium {
    pub fn new(blocks: usize) -> Self {
        Self {
            durable: vec![[0xA5; BLOCK_BYTES]; blocks],
            waiting: Vec::new(),
            operations: 0,
            fails_from: usize::MAX,
            fails_until: usize::MAX,
            writes_of: vec![0; blocks],
        }
    }

    fn step(&mut self) -> Result<(), DiskError> {
        let now = self.operations;
        self.operations += 1;
        if (self.fails_from..self.fails_until).contains(&now) {
            Err(DiskError)
        } else {
            Ok(())
        }
    }

    pub fn lose_power(&mut self, mut survives: impl FnMut(usize, usize) -> bool) {
        for (number, (block, contents)) in self.waiting.drain(..).enumerate() {
            for sector in 0..SECTORS {
                if survives(number, sector) {
                    let place = sector * SECTOR_BYTES..(sector + 1) * SECTOR_BYTES;
                    self.durable[block as usize][place.clone()].copy_from_slice(&contents[place]);
                }
            }
        }
        self.fails_from = usize::MAX;
    }
}

#[derive(Clone)]
pub struct SharedDisk(pub Rc<RefCell<Medium>>);

impl SharedDisk {
    pub fn new(blocks: usize) -> Self {
        Self::holding(Medium::new(blocks))
    }

    pub fn holding(medium: Medium) -> Self {
        Self(Rc::new(RefCell::new(medium)))
    }

    pub fn snapshot(&self) -> Medium {
        self.0.borrow().clone()
    }
}

impl Disk for SharedDisk {
    fn blocks(&self) -> u32 {
        u32::try_from(self.0.borrow().durable.len()).unwrap()
    }

    fn read(&mut self, block: u32, into: &mut Block) -> Result<(), DiskError> {
        let medium = self.0.borrow();
        if medium.operations >= medium.fails_from && medium.operations < medium.fails_until {
            return Err(DiskError);
        }
        let latest = medium.waiting.iter().rev().find(|(at, _)| *at == block);
        let stored = medium.durable.get(block as usize);
        *into = *latest
            .map(|(_, contents)| contents)
            .or(stored)
            .ok_or(DiskError)?;
        Ok(())
    }

    fn write(&mut self, block: u32, from: &Block) -> Result<(), DiskError> {
        let mut medium = self.0.borrow_mut();
        medium.waiting.push((block, *from));
        medium.writes_of[block as usize] += 1;
        medium.step()
    }

    fn flush(&mut self) -> Result<(), DiskError> {
        let mut medium = self.0.borrow_mut();
        medium.step()?;
        medium.lose_power_after_writing();
        Ok(())
    }
}

impl Medium {
    fn lose_power_after_writing(&mut self) {
        for (block, contents) in self.waiting.drain(..) {
            self.durable[block as usize] = contents;
        }
    }
}

pub fn create(disk: &SharedDisk, seed: u64) -> Result<TestStore, StoreError> {
    Store::create(disk.clone(), Numbers(seed), PASSCODE, QUICK, LIMITS)
}

pub fn open(disk: &SharedDisk, seed: u64, passcode: &[u8]) -> Result<TestStore, StoreError> {
    Store::open(disk.clone(), Numbers(seed), passcode, LIMITS)
}

pub fn contents(store: &mut TestStore) -> Result<Contents, StoreError> {
    let mut all = Contents::new();
    let apps: Vec<u32> = store.apps().collect();
    for app in apps {
        let names: Vec<Vec<u8>> = store.files(app)?.map(|(name, _)| name.to_vec()).collect();
        for name in names {
            let file = read(store, app, &name)?;
            all.insert((app, name), file);
        }
    }
    Ok(all)
}

pub fn read(store: &mut TestStore, app: u32, name: &[u8]) -> Result<Vec<u8>, StoreError> {
    let length = usize::try_from(store.length(app, name)?).unwrap();
    let mut file = vec![0; length];
    assert_eq!(store.read(app, name, 0, &mut file)?, length);
    Ok(file)
}

pub fn pattern(seed: u64, length: usize) -> Vec<u8> {
    let mut bytes = vec![0; length];
    Numbers(seed).fill(&mut bytes);
    bytes
}
