use crate::disk::{BLOCK_BYTES, Disk, Randomness};
use crate::error::StoreError;
use crate::listing::{
    Files, MOST_APPS, MOST_FILES, decode_files, decode_table, encode_files, encode_table, is_name,
};
use crate::object::{Kind, Object, Writer, blocks_for};
use crate::root::{Candidate, Lock, Root, SLOTS, Unlocked, candidates, unlock_newest};
use crate::seal::{Effort, Key};
use crate::space::Space;
use crate::tries::{FIRST_FREE_BLOCK, Tries};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use choscormobile_store_api::OPEN_WORDS;

pub const LEAST_BLOCKS: u32 = 2 * (FIRST_FREE_BLOCK + KEPT_FOR_REMOVING);
pub const MOST_BLOCKS: u32 = 1 << 24;

const KEPT_FOR_REMOVING: u32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub blocks_per_app: u32,
}

struct App {
    key: Key,
    listing: Object,
    files: Result<Files, StoreError>,
}

impl App {
    fn blocks(&self) -> u32 {
        self.files.as_ref().map_or(0, |files| {
            files
                .values()
                .map(|file| blocks_for(file.length()).unwrap_or(0))
                .fold(0, u32::saturating_add)
        })
    }
}

pub struct FileWriter {
    app: u32,
    writer: Writer,
}

impl FileWriter {
    pub const fn app(&self) -> u32 {
        self.app
    }
}

pub struct Store<D, R> {
    disk: D,
    random: R,
    space: Space,
    master: Key,
    lock: Lock,
    generation: u64,
    table: Object,
    apps: BTreeMap<u32, App>,
    limits: Limits,
    must_reopen: bool,
}

pub fn exists(disk: &mut impl Disk) -> Result<bool, StoreError> {
    Ok(!candidates(disk)?.is_empty())
}

pub fn wrong_tries(disk: &mut impl Disk) -> Result<u64, StoreError> {
    Ok(tries(disk)?.wrong)
}

pub fn open_words(disk: &mut impl Disk) -> Result<[u64; OPEN_WORDS], StoreError> {
    Ok(tries(disk)?.open_words)
}

pub fn keep_open_word(disk: &mut impl Disk, place: usize, word: u64) -> Result<(), StoreError> {
    tries(disk)?.keep(disk, place, word).map(|_| ())
}

fn tries(disk: &mut impl Disk) -> Result<Tries, StoreError> {
    if exists(disk)? {
        Tries::load(disk)
    } else {
        Err(StoreError::NoStore)
    }
}

pub fn erase(disk: &mut impl Disk) -> Result<(), StoreError> {
    let nothing = Box::new([0; BLOCK_BYTES]);
    let newest = match candidates(disk) {
        Ok(found) => found.first().map_or(0, |newest| newest.slot),
        Err(StoreError::NewerFormat) => 0,
        Err(problem) => return Err(problem),
    };
    for slot in (0..SLOTS).filter(|slot| *slot != newest) {
        disk.write(slot, &nothing)?;
    }
    disk.flush()?;
    disk.write(newest, &nothing)?;
    Ok(disk.flush()?)
}

impl<D: Disk, R: Randomness> Store<D, R> {
    pub fn create(
        mut disk: D,
        mut random: R,
        passcode: &[u8],
        effort: Effort,
        limits: Limits,
    ) -> Result<Self, StoreError> {
        let blocks = disk.blocks().min(MOST_BLOCKS);
        if blocks < LEAST_BLOCKS {
            return Err(StoreError::DiskTooSmall);
        }
        erase(&mut disk)?;
        Tries::load(&mut disk)?.count(&mut disk, 0)?;
        let master = Key::new(random.bytes());
        let lock = Lock::new(&master, passcode, effort, &mut random)?;
        let space = Space::new(FIRST_FREE_BLOCK, blocks, FIRST_FREE_BLOCK)?;
        let mut store = Self {
            disk,
            random,
            space,
            master,
            lock,
            generation: 0,
            table: Object::default(),
            apps: BTreeMap::new(),
            limits,
            must_reopen: false,
        };
        store.write_root(Object::default())?;
        Ok(store)
    }

    pub fn open(
        mut disk: D,
        random: R,
        passcode: &[u8],
        limits: Limits,
    ) -> Result<Self, StoreError> {
        let found = candidates(&mut disk)?;
        let Unlocked { root, lock, master } = unlock_counted(&mut disk, &found, passcode)?;
        forget_other_locks(&mut disk, &found, &lock)?;
        if root.blocks > disk.blocks() || root.blocks > MOST_BLOCKS {
            return Err(StoreError::Damaged);
        }
        let mut space = Space::new(FIRST_FREE_BLOCK, root.blocks, root.cursor)?;
        let sealed_as = (Kind::Table, &master);
        root.table
            .visit_blocks(&mut disk, sealed_as, &mut |block| space.claim(block))?;
        let table = decode_table(&root.table.read_all(&mut disk, sealed_as)?)?;
        let mut apps = BTreeMap::new();
        for entry in table {
            let files = match load_files(&mut disk, &mut space, &entry.key, &entry.listing) {
                Err(StoreError::Damaged) => Err(StoreError::Damaged),
                loaded => Ok(loaded?),
            };
            let app = App {
                key: entry.key,
                listing: entry.listing,
                files,
            };
            if apps.insert(entry.app, app).is_some() {
                return Err(StoreError::Damaged);
            }
        }
        Ok(Self {
            disk,
            random,
            space,
            master,
            lock,
            generation: root.generation,
            table: root.table,
            apps,
            limits,
            must_reopen: false,
        })
    }

    pub const fn blocks(&self) -> u32 {
        self.space.blocks()
    }

    pub const fn free_blocks(&self) -> u32 {
        self.space.free()
    }

    pub fn used_blocks(&self, app: u32) -> u32 {
        self.apps.get(&app).map_or(0, App::blocks)
    }

    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub fn apps(&self) -> impl Iterator<Item = u32> {
        self.apps.keys().copied()
    }

    pub fn files(
        &self,
        app: u32,
    ) -> Result<impl ExactSizeIterator<Item = (&[u8], u64)>, StoreError> {
        static NO_FILES: Files = Files::new();
        let files = match self.apps.get(&app) {
            Some(app) => app.files.as_ref().map_err(|problem| *problem)?,
            None => &NO_FILES,
        };
        Ok(files
            .iter()
            .map(|(name, object)| (name.as_slice(), object.length())))
    }

    pub fn length(&self, app: u32, name: &[u8]) -> Result<u64, StoreError> {
        Ok(self.file(app, name)?.1.length())
    }

    pub fn read(
        &mut self,
        app: u32,
        name: &[u8],
        offset: u64,
        into: &mut [u8],
    ) -> Result<usize, StoreError> {
        let (key, file) = self.file(app, name)?;
        let key = key.clone();
        file.read(&mut self.disk, (Kind::File, &key), offset, into)
    }

    fn file(&self, app: u32, name: &[u8]) -> Result<(&Key, Object), StoreError> {
        let app = self.apps.get(&app).ok_or(StoreError::NotFound)?;
        let files = app.files.as_ref().map_err(|problem| *problem)?;
        let file = files.get(name).ok_or(StoreError::NotFound)?;
        Ok((&app.key, *file))
    }

    pub fn start_file(&mut self, app: u32) -> Result<FileWriter, StoreError> {
        self.check_usable()?;
        if !self.apps.contains_key(&app) {
            if self.apps.len() == MOST_APPS {
                return Err(StoreError::DiskFull);
            }
            let made = App {
                key: Key::new(self.random.bytes()),
                listing: Object::default(),
                files: Ok(Files::new()),
            };
            self.apps.insert(app, made);
        }
        let entry = &self.apps[&app];
        entry.files.as_ref().map_err(|problem| *problem)?;
        let writer = Writer::new(Kind::File, &entry.key, &mut self.random, KEPT_FOR_REMOVING);
        Ok(FileWriter { app, writer })
    }

    pub fn append(&mut self, file: &mut FileWriter, contents: &[u8]) -> Result<(), StoreError> {
        self.check_usable()?;
        let length = file.writer.length() + contents.len() as u64;
        let others = self.apps.get(&file.app).map_or(0, App::blocks);
        let planned = blocks_for(length).map_err(|_| StoreError::AppFull)?;
        if others.saturating_add(planned) > self.limits.blocks_per_app {
            return Err(StoreError::AppFull);
        }
        let result = file
            .writer
            .append(&mut self.disk, &mut self.space, contents);
        self.note_disk_errors(result)
    }

    pub fn cancel_file(&mut self, file: FileWriter) {
        self.release(file.writer.into_blocks());
    }

    pub fn finish_file(&mut self, mut file: FileWriter, name: &[u8]) -> Result<(), StoreError> {
        let result = self.check_usable().and_then(|()| {
            let belongs = self
                .apps
                .get(&file.app)
                .is_some_and(|app| app.key == *file.writer.key());
            if !is_name(name) {
                Err(StoreError::BadName)
            } else if belongs {
                let object = file.writer.finish(&mut self.disk, &mut self.space)?;
                self.change_file(file.app, name, Some(object))
            } else {
                Err(StoreError::NotFound)
            }
        });
        if result.is_err() {
            self.cancel_file(file);
        }
        self.note_disk_errors(result)
    }

    pub fn write(&mut self, app: u32, name: &[u8], contents: &[u8]) -> Result<(), StoreError> {
        let mut file = self.start_file(app)?;
        match self.append(&mut file, contents) {
            Ok(()) => self.finish_file(file, name),
            Err(problem) => {
                self.cancel_file(file);
                Err(problem)
            }
        }
    }

    pub fn remove(&mut self, app: u32, name: &[u8]) -> Result<(), StoreError> {
        self.check_usable()?;
        self.file(app, name)?;
        let result = self.change_file(app, name, None);
        self.note_disk_errors(result)
    }

    pub fn remove_app(&mut self, app: u32) -> Result<(), StoreError> {
        self.check_usable()?;
        let result = self.change_app(app, None, 0);
        self.note_disk_errors(result)
    }

    pub fn change_passcode(&mut self, passcode: &[u8], effort: Effort) -> Result<(), StoreError> {
        self.check_usable()?;
        let lock = Lock::new(&self.master, passcode, effort, &mut self.random)?;
        self.lock = lock;
        let result = self.write_root(self.table).and_then(|()| {
            let found = candidates(&mut self.disk)?;
            forget_other_locks(&mut self.disk, &found, &self.lock)
        });
        if result.is_err() {
            self.must_reopen = true;
        }
        result
    }

    fn change_file(
        &mut self,
        app: u32,
        name: &[u8],
        file: Option<Object>,
    ) -> Result<(), StoreError> {
        let entry = self.apps.get(&app).ok_or(StoreError::NotFound)?;
        let mut files = entry.files.clone()?;
        let key = entry.key.clone();
        let old_listing = entry.listing;
        let replaced = match file {
            Some(file) => files.insert(name.to_vec(), file),
            None => files.remove(name),
        };
        if files.len() > MOST_FILES {
            return Err(StoreError::AppFull);
        }
        let mut obsolete = Vec::new();
        if let Some(replaced) = replaced {
            self.collect_blocks(&replaced, (Kind::File, &key), &mut obsolete)?;
        }
        self.collect_blocks(&old_listing, (Kind::Listing, &key), &mut obsolete)?;
        let kept_free = if file.is_some() { KEPT_FOR_REMOVING } else { 0 };
        let encoded = encode_files(&files);
        let (listing, written) = self.write_object(Kind::Listing, &key, &encoded, kept_free)?;
        let changed = App {
            key,
            listing,
            files: Ok(files),
        };
        if let Err(problem) = self.change_app(app, Some(changed), kept_free) {
            self.release(written);
            return Err(problem);
        }
        self.release(obsolete);
        Ok(())
    }

    fn change_app(
        &mut self,
        app: u32,
        changed: Option<App>,
        kept_free: u32,
    ) -> Result<(), StoreError> {
        let mut obsolete = Vec::new();
        if changed.is_none() {
            let removed = self.apps.get(&app).ok_or(StoreError::NotFound)?;
            let (key, listing) = (removed.key.clone(), removed.listing);
            let files: Vec<Object> = match &removed.files {
                Ok(files) => files.values().copied().collect(),
                Err(_) => Vec::new(),
            };
            self.collect_blocks(&listing, (Kind::Listing, &key), &mut obsolete)?;
            for file in files {
                self.collect_blocks(&file, (Kind::File, &key), &mut obsolete)?;
            }
        }
        let master = self.master.clone();
        let old_table = self.table;
        self.collect_blocks(&old_table, (Kind::Table, &master), &mut obsolete)?;
        let before = match changed {
            Some(changed) => self.apps.insert(app, changed),
            None => self.apps.remove(&app),
        };
        let bytes = encode_table(
            self.apps
                .iter()
                .map(|(app, entry)| (*app, &entry.key, &entry.listing)),
        );
        let saved = self
            .write_object(Kind::Table, &master, &bytes, kept_free)
            .and_then(|(table, _)| self.write_root(table));
        if let Err(problem) = saved {
            if let Some(before) = before {
                self.apps.insert(app, before);
            }
            return Err(problem);
        }
        self.release(obsolete);
        Ok(())
    }

    fn write_object(
        &mut self,
        kind: Kind,
        key: &Key,
        contents: &[u8],
        kept_free: u32,
    ) -> Result<(Object, Vec<u32>), StoreError> {
        let mut writer = Writer::new(kind, key, &mut self.random, kept_free);
        let written = writer
            .append(&mut self.disk, &mut self.space, contents)
            .and_then(|()| writer.finish(&mut self.disk, &mut self.space));
        let blocks = writer.into_blocks();
        match written {
            Ok(object) => Ok((object, blocks)),
            Err(problem) => {
                self.release(blocks);
                Err(problem)
            }
        }
    }

    fn write_root(&mut self, table: Object) -> Result<(), StoreError> {
        let root = Root {
            generation: self.generation + 1,
            table,
            cursor: self.space.cursor(),
            blocks: self.space.blocks(),
        };
        self.disk.flush()?;
        root.write(&mut self.disk, &self.lock, &self.master, &mut self.random)?;
        self.disk.flush()?;
        self.generation = root.generation;
        self.table = table;
        Ok(())
    }

    fn collect_blocks(
        &mut self,
        object: &Object,
        sealed_as: (Kind, &Key),
        blocks: &mut Vec<u32>,
    ) -> Result<(), StoreError> {
        let visited = object.visit_blocks(&mut self.disk, sealed_as, &mut |block| {
            blocks.push(block);
            Ok(())
        });
        match visited {
            Err(StoreError::Damaged) => Ok(()),
            other => other,
        }
    }

    fn release(&mut self, blocks: Vec<u32>) {
        for block in blocks {
            self.space.release(block);
        }
    }

    const fn check_usable(&self) -> Result<(), StoreError> {
        if self.must_reopen {
            Err(StoreError::MustReopen)
        } else {
            Ok(())
        }
    }

    const fn note_disk_errors<T>(
        &mut self,
        result: Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        if matches!(result, Err(StoreError::Disk)) {
            self.must_reopen = true;
        }
        result
    }
}

fn unlock_counted(
    disk: &mut impl Disk,
    found: &[Box<Candidate>],
    passcode: &[u8],
) -> Result<Unlocked, StoreError> {
    if found.is_empty() {
        return Err(StoreError::NoStore);
    }
    let before = Tries::load(disk)?;
    let counted = before.count(disk, before.wrong.saturating_add(1))?;
    let unlocked = unlock_newest(found, passcode);
    if matches!(unlocked, Ok(_) | Err(StoreError::Damaged)) {
        counted.count(disk, 0)?;
    }
    unlocked
}

fn load_files(
    disk: &mut impl Disk,
    space: &mut Space,
    key: &Key,
    listing: &Object,
) -> Result<Files, StoreError> {
    let sealed_as = (Kind::Listing, key);
    listing.visit_blocks(disk, sealed_as, &mut |block| space.claim(block))?;
    let files = decode_files(&listing.read_all(disk, sealed_as)?)?;
    for file in files.values() {
        match file.visit_blocks(disk, (Kind::File, key), &mut |block| space.claim(block)) {
            Ok(()) | Err(StoreError::Damaged) => {}
            Err(problem) => return Err(problem),
        }
    }
    Ok(files)
}

fn forget_other_locks(
    disk: &mut impl Disk,
    found: &[Box<Candidate>],
    lock: &Lock,
) -> Result<(), StoreError> {
    let nothing = Box::new([0; BLOCK_BYTES]);
    let mut forgot = false;
    for other in found.iter().filter(|other| other.lock != *lock) {
        disk.write(other.slot, &nothing)?;
        forgot = true;
    }
    if forgot {
        disk.flush()?;
    }
    Ok(())
}
