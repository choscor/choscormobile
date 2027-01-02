use choscormobile_kcore::capability::ProcessId;
use choscormobile_kcore::frames::{FrameError, FrameIndex, FrameMemory};
use choscormobile_kcore::paging::{
    Descriptor, ENTRIES_PER_TABLE, PAGE_BYTES, PAGE_SIZE, PhysicalPage, USER_END, USER_START,
    UserAccess,
};
use choscormobile_kcore::spaces::{SpaceError, SpaceMemory, Spaces};
use std::collections::HashMap;

const START: u64 = 0x4100_0000;
const FRAMES: usize = 24;
const OWNERS: usize = 3;
const QUOTA: u16 = 11;
const SHARED: u64 = START + FRAMES as u64 * PAGE_SIZE;
const ADDRESSES: [u64; 8] = [
    USER_START,
    USER_START + PAGE_SIZE,
    0x1F_F000,
    0x20_0000,
    0x3FFF_F000,
    0x4000_0000,
    0x7000_0000,
    USER_END - PAGE_SIZE,
];

struct Ram(Vec<[u64; ENTRIES_PER_TABLE]>);

impl Ram {
    fn full_of_old_data() -> Self {
        Self(vec![[u64::MAX; ENTRIES_PER_TABLE]; FRAMES])
    }

    fn frame_at(address: u64) -> Option<usize> {
        let frame = usize::try_from(address.checked_sub(START)? / PAGE_SIZE).unwrap();
        (frame < FRAMES).then_some(frame)
    }

    fn index_like_a_processor(address: u64, level: u32) -> usize {
        let bits = address >> (39 - 9 * level) & 0x1FF;
        usize::try_from(bits).unwrap()
    }

    fn walk_like_a_processor(&self, root: PhysicalPage, address: u64) -> Option<Descriptor> {
        let mut table = root.address();
        for level in 1..=3 {
            let frame = Self::frame_at(table).expect("a table lies in a frame");
            let found = Descriptor(self.0[frame][Self::index_like_a_processor(address, level)]);
            if level == 3 || !found.is_valid() {
                return found.is_valid().then_some(found);
            }
            assert_eq!(found.0 & 3, 3);
            table = found.target().address();
        }
        unreachable!()
    }
}

impl FrameMemory for Ram {
    fn clear(&mut self, frame: FrameIndex) {
        self.0[frame.index()] = [0; ENTRIES_PER_TABLE];
    }
}

impl SpaceMemory for Ram {
    fn first_page(&self) -> PhysicalPage {
        PhysicalPage::new(START).unwrap()
    }

    fn read_entry(&self, table: FrameIndex, index: usize) -> Descriptor {
        Descriptor(self.0[table.index()][index])
    }

    fn write_entry(&mut self, table: FrameIndex, index: usize, descriptor: Descriptor) {
        self.0[table.index()][index] = descriptor.0;
    }

    fn fill(&mut self, frame: FrameIndex, contents: &[u8]) {
        for (word, bytes) in self.0[frame.index()].iter_mut().zip(contents.chunks(8)) {
            let mut whole = [0; 8];
            whole[..bytes.len()].copy_from_slice(bytes);
            *word = u64::from_le_bytes(whole);
        }
    }
}

type Small = Spaces<FRAMES, OWNERS>;

fn spaces_with_quotas() -> Small {
    let mut spaces = Small::new();
    for owner in 0..OWNERS {
        spaces
            .set_quota(ProcessId::from_index(owner), 2, QUOTA)
            .unwrap();
    }
    spaces
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Own(u64),
    Shared(u64, UserAccess),
}

fn assert_exactly_these_pages_are_reached(
    spaces: &Small,
    ram: &Ram,
    expected: &[Option<HashMap<u64, Page>>; OWNERS],
) {
    let mut given = HashMap::new();
    for (owner, pages) in expected.iter().enumerate() {
        let process = ProcessId::from_index(owner);
        let root = spaces.root_page(process, ram);
        assert_eq!(root.is_some(), pages.is_some());
        let Some((root, pages)) = root.zip(pages.as_ref()) else {
            assert_eq!(spaces.frames().held_by(process), 0);
            continue;
        };
        for address in ADDRESSES {
            let found = ram.walk_like_a_processor(root, address);
            match pages.get(&address) {
                None => assert_eq!(found, None),
                Some(Page::Shared(target, access)) => {
                    let target = PhysicalPage::new(*target).unwrap();
                    assert_eq!(found, Some(access.descriptor(target)));
                }
                Some(Page::Own(contents)) => {
                    let found = found.unwrap();
                    let frame = Ram::frame_at(found.target().address()).unwrap();
                    assert_eq!(given.insert(frame, owner), None);
                    assert_eq!(
                        spaces.frames().owner_of(FrameIndex::from_index(frame)),
                        Some(process)
                    );
                    assert_eq!(ram.0[frame], [*contents; ENTRIES_PER_TABLE]);
                }
            }
        }
    }
    assert!(spaces.frames().is_consistent());
}

struct Dice(u64);

impl Dice {
    const fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as u32 as usize % limit
    }
}

#[test]
fn processes_reach_exactly_what_they_were_given_whatever_they_write() {
    let mut spaces = spaces_with_quotas();
    let mut ram = Ram::full_of_old_data();
    let mut expected: [Option<HashMap<u64, Page>>; OWNERS] = [const { None }; OWNERS];
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut done = [0; 7];
    for _ in 0..60_000 {
        let owner = dice.below(OWNERS);
        let process = ProcessId::from_index(owner);
        let address = ADDRESSES[dice.below(ADDRESSES.len())];
        let pages = &mut expected[owner];
        let choice = dice.below(24);
        if choice == 0 {
            spaces.close(process);
            *pages = None;
            done[0] += 1;
        } else if choice < 4 {
            match spaces.open(process, &mut ram) {
                Ok(()) => assert_eq!(pages.replace(HashMap::new()), None),
                Err(SpaceError::AlreadyOpen) => assert!(pages.is_some()),
                Err(error) => assert_eq!(error, SpaceError::NoFrame(FrameError::OutOfMemory)),
            }
            done[1] += 1;
        } else if choice < 12 {
            let contents = if dice.below(2) == 0 { 0 } else { dice.0 };
            let bytes = contents.to_le_bytes().repeat(ENTRIES_PER_TABLE);
            assert_eq!(bytes.len(), PAGE_BYTES);
            let stored = if contents == 0 { &[][..] } else { &bytes };
            match (spaces.add(process, address, stored, &mut ram), pages) {
                (Ok(()), Some(pages)) => {
                    assert_eq!(pages.insert(address, Page::Own(contents)), None);
                    done[2] += 1;
                }
                (Err(SpaceError::AlreadyMapped), Some(pages)) => {
                    assert!(pages.contains_key(&address));
                }
                (Err(SpaceError::NotOpen), None) => {}
                (Err(SpaceError::NoFrame(_)), Some(_)) => done[3] += 1,
                (outcome, _) => panic!("{outcome:?}"),
            }
        } else if choice < 15 {
            let target = SHARED + dice.below(4) as u64 * PAGE_SIZE;
            let access = UserAccess::ALL[dice.below(UserAccess::ALL.len())];
            let page = (PhysicalPage::new(target).unwrap(), access);
            if spaces.share(process, address, page, &mut ram).is_ok() {
                let pages = pages.as_mut().unwrap();
                assert_eq!(pages.insert(address, Page::Shared(target, access)), None);
                done[4] += 1;
            }
        } else if choice < 21 {
            let here = pages
                .as_ref()
                .and_then(|pages| pages.get(&address))
                .copied();
            let outcome = spaces.take_back(process, address, &mut ram);
            match here {
                None => assert_eq!(outcome, Err(SpaceError::BadAddress)),
                Some(Page::Shared(..)) => assert_eq!(outcome, Err(SpaceError::NotYours)),
                Some(Page::Own(_)) => {
                    assert_eq!(outcome, Ok(()));
                    pages.as_mut().unwrap().remove(&address);
                    done[5] += 1;
                }
            }
        } else if let Some(Page::Own(contents)) =
            pages.as_mut().and_then(|pages| pages.get_mut(&address))
        {
            let target = START + dice.below(FRAMES + 4) as u64 * PAGE_SIZE;
            let forged = UserAccess::ReadWrite.descriptor(PhysicalPage::new(target).unwrap());
            let root = spaces.root_page(process, &ram).unwrap();
            let found = ram.walk_like_a_processor(root, address).unwrap();
            let frame = Ram::frame_at(found.target().address()).unwrap();
            ram.0[frame] = [forged.0; ENTRIES_PER_TABLE];
            *contents = forged.0;
            done[6] += 1;
        }
        assert_exactly_these_pages_are_reached(&spaces, &ram, &expected);
    }
    println!("closed, tried to open, added, refused, shared, taken back, overwritten: {done:?}");
    assert!(done.iter().all(|times| *times > 100));
}

#[test]
fn a_frame_is_never_shared_as_if_it_belonged_to_nobody() {
    let mut spaces = spaces_with_quotas();
    let mut ram = Ram::full_of_old_data();
    let [first, second] = [0, 1].map(ProcessId::from_index);
    spaces.open(first, &mut ram).unwrap();
    for frame in 0..FRAMES as u64 {
        let target = PhysicalPage::new(START + frame * PAGE_SIZE).unwrap();
        let page = (target, UserAccess::ReadOnly);
        assert_eq!(
            spaces.share(first, USER_START, page, &mut ram),
            Err(SpaceError::NotYours)
        );
    }
    for target in [START - PAGE_SIZE, SHARED] {
        let page = (PhysicalPage::new(target).unwrap(), UserAccess::ReadOnly);
        assert_eq!(
            spaces.share(second, USER_START, page, &mut ram),
            Err(SpaceError::NotOpen)
        );
        let address = USER_START + target % (2 * PAGE_SIZE);
        assert_eq!(spaces.share(first, address, page, &mut ram), Ok(()));
    }
}

#[test]
fn addresses_that_no_process_may_use_are_refused() {
    let mut spaces = spaces_with_quotas();
    let mut ram = Ram::full_of_old_data();
    let owner = ProcessId(0);
    spaces.open(owner, &mut ram).unwrap();
    for address in [
        0,
        USER_START - PAGE_SIZE,
        USER_START + 1,
        USER_END,
        u64::MAX,
    ] {
        let page = (PhysicalPage::new(SHARED).unwrap(), UserAccess::ReadOnly);
        for outcome in [
            spaces.add(owner, address, &[], &mut ram),
            spaces.share(owner, address, page, &mut ram),
            spaces.take_back(owner, address, &mut ram),
        ] {
            assert_eq!(outcome, Err(SpaceError::BadAddress));
        }
    }
    assert_eq!(
        spaces.open(ProcessId(3), &mut ram),
        Err(SpaceError::NoFrame(FrameError::UnknownOwner))
    );
}
