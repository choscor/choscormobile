use choscormobile_slots::chip::{Chip, WORD};
use choscormobile_slots::counter::OneWayBits;
use choscormobile_slots::layout::ERASED_TOGETHER;
use choscormobile_slots::marks::Marks;
use choscormobile_slots::running::Running;
use choscormobile_startup::install::{Install, MOST_SYSTEM_BYTES, Problem};
use choscormobile_startup::{
    BYTES_BEFORE_SYSTEM, Claim, Maker, SECRET_BYTES, Secret, System, sign, trusted,
};
use std::cell::RefCell;
use std::rc::Rc;

const WORDS: usize = 3 * ERASED_TOGETHER / WORD;
const SYSTEM_BYTES: usize = ERASED_TOGETHER + 4097;

const RUNNING: Running = Running {
    slot: choscormobile_slots::Slot::First,
    age: 3,
    version: 5,
};

#[derive(Clone)]
struct Power {
    steps_left: Rc<RefCell<usize>>,
}

impl Power {
    fn steps(steps: usize) -> Self {
        Self {
            steps_left: Rc::new(RefCell::new(steps)),
        }
    }

    fn use_step(&self) -> bool {
        let mut left = self.steps_left.borrow_mut();
        let has_power = *left > 0;
        *left = left.saturating_sub(1);
        has_power
    }
}

#[derive(Clone)]
struct Memory {
    words: Rc<RefCell<Vec<u32>>>,
    power: Power,
    broken_word: Option<usize>,
}

impl OneWayBits for Memory {
    fn read(&self, word: usize) -> u32 {
        self.words.borrow()[word]
    }

    fn clear(&mut self, word: usize, kept: u32) {
        self.write(word * WORD, &[kept]);
    }
}

impl Chip for Memory {
    fn erase(&mut self, offset: usize) {
        assert!(offset.is_multiple_of(ERASED_TOGETHER));
        for half in 0..2 {
            if self.power.use_step() {
                let words = ERASED_TOGETHER / WORD / 2;
                let start = offset / WORD + half * words;
                self.words.borrow_mut()[start..start + words].fill(u32::MAX);
            }
        }
    }

    fn write(&mut self, offset: usize, words: &[u32]) {
        for part in [0..words.len() / 2, words.len() / 2..words.len()] {
            if !part.is_empty() && self.power.use_step() {
                for place in part {
                    let number = offset / WORD + place;
                    if self.broken_word != Some(number) {
                        self.words.borrow_mut()[number] &= words[place];
                    }
                }
            }
        }
    }
}

struct Slot {
    marks: Memory,
    system: Memory,
}

impl Slot {
    fn holding(image: &[u8], steps: usize) -> Self {
        let power = Power::steps(steps);
        let memory = |words: Vec<u32>| Memory {
            words: Rc::new(RefCell::new(words)),
            power: power.clone(),
            broken_word: None,
        };
        let mut words = vec![0; WORDS];
        for (word, bytes) in words.iter_mut().zip(image.chunks(WORD)) {
            let mut whole = [0; WORD];
            whole[..bytes.len()].copy_from_slice(bytes);
            *word = u32::from_le_bytes(whole);
        }
        let mut marks = vec![u32::MAX; ERASED_TOGETHER / WORD];
        marks[..2].fill(0);
        Self {
            marks: memory(marks),
            system: memory(words),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let words = self.system.words.borrow();
        words.iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    fn marks(&self) -> Marks {
        Marks::read(&self.marks)
    }

    fn install(&self, maker: Maker, image: &[u8], part: usize) -> Result<Claim, Problem> {
        let mut install = Install::new(self.marks.clone(), self.system.clone(), maker, RUNNING);
        for part in image.chunks(part) {
            install.add(part)?;
        }
        install.finish()
    }
}

fn secret() -> Secret {
    Secret::from_bytes(&[7; SECRET_BYTES])
}

fn image_of(version: u32, age: u32, length: usize) -> Vec<u8> {
    let bytes: Vec<u8> = (0..length)
        .map(|place| (place * 31 + version as usize).to_le_bytes()[0])
        .collect();
    let system = System {
        age,
        version,
        bytes: &bytes,
    };
    sign(system, &secret()).unwrap()
}

fn claim_of(image: &[u8]) -> Claim {
    Claim::read(image).unwrap()
}

#[test]
fn a_newer_system_is_installed_whole_with_fresh_marks() {
    let image = image_of(6, 3, SYSTEM_BYTES);
    for part in [1000, 4096, 65_536, image.len()] {
        let slot = Slot::holding(&image_of(4, 3, SYSTEM_BYTES), usize::MAX);
        assert_eq!(
            slot.install(secret().maker(), &image, part),
            Ok(claim_of(&image))
        );
        assert!(slot.bytes().starts_with(&image));
        let fresh = Marks {
            tries: 0,
            works: false,
        };
        assert_eq!(slot.marks(), fresh);
    }
}

#[test]
fn a_system_that_cannot_be_an_update_changes_nothing() {
    let old = image_of(4, 3, SYSTEM_BYTES);
    let mut too_large = image_of(6, 3, 1);
    let length = u32::try_from(MOST_SYSTEM_BYTES + 1).unwrap().to_le_bytes();
    too_large[BYTES_BEFORE_SYSTEM - WORD..BYTES_BEFORE_SYSTEM].copy_from_slice(&length);
    let mut unsigned = image_of(6, 3, 1);
    unsigned[0] ^= 1;
    for (image, problem) in [
        (image_of(5, 3, 1), Problem::NotNewer),
        (image_of(4, 9, 1), Problem::NotNewer),
        (image_of(6, 2, 1), Problem::NotNewer),
        (too_large, Problem::TooLarge),
        (unsigned, Problem::NotASystem),
        (old[..100].to_vec(), Problem::NotASystem),
    ] {
        let slot = Slot::holding(&old, usize::MAX);
        let before = (slot.bytes(), slot.marks());
        assert_eq!(slot.install(secret().maker(), &image, 999), Err(problem));
        assert!((slot.bytes(), slot.marks()) == before, "{problem:?}");
    }
}

#[test]
fn a_changed_or_foreign_system_never_gets_its_start() {
    let image = image_of(6, 3, SYSTEM_BYTES);
    let mut changed = image.clone();
    changed[BYTES_BEFORE_SYSTEM + 70_000] ^= 1;
    let mut other_signature = image.clone();
    other_signature[5000] ^= 1;
    let longer = [&image[..], &[0]].concat();
    let shorter = image[..image.len() - 1].to_vec();
    let other = Secret::from_bytes(&[8; SECRET_BYTES]).maker();
    for (maker, image) in [
        (secret().maker(), changed),
        (secret().maker(), other_signature),
        (secret().maker(), longer),
        (secret().maker(), shorter),
        (other, image),
    ] {
        let slot = Slot::holding(&image_of(4, 3, SYSTEM_BYTES), usize::MAX);
        assert_eq!(slot.install(maker, &image, 4096), Err(Problem::Changed));
        assert_eq!(Claim::read(&slot.bytes()), None);
    }
}

#[test]
fn a_power_cut_at_any_step_leaves_no_copy_or_a_whole_one() {
    let image = image_of(6, 3, SYSTEM_BYTES);
    let old = image_of(4, 3, SYSTEM_BYTES);
    let maker = secret().maker();
    let mut ends = [0; 3];
    for steps in 0.. {
        let slot = Slot::holding(&old, steps);
        let installed = slot.install(maker, &image, 65_536);
        let bytes = slot.bytes();
        let end = match Claim::read(&bytes) {
            None => 0,
            Some(claim) => {
                let length = usize::try_from(claim.image_bytes()).unwrap();
                let system = trusted(&bytes[..length], &maker, 0).expect("a whole copy");
                if system.version == 4 {
                    assert!(slot.marks().works);
                    1
                } else {
                    assert_eq!(slot.marks().tries, 0);
                    assert!(!slot.marks().works);
                    2
                }
            }
        };
        ends[end] += 1;
        assert_eq!(installed.is_ok(), end == 2, "after {steps} steps");
        if installed.is_ok() {
            break;
        }
    }
    assert!(ends[0] > 100 && ends[1] == 1 && ends[2] == 1, "{ends:?}");
}

#[test]
fn a_word_that_the_chip_does_not_take_is_noticed() {
    let image = image_of(6, 3, SYSTEM_BYTES);
    for word in [0, 1, 2, 1500, image.len() / WORD - 1] {
        let mut slot = Slot::holding(&image_of(4, 3, SYSTEM_BYTES), usize::MAX);
        slot.system.broken_word = Some(word);
        let installed = slot.install(secret().maker(), &image, 4096);
        assert_eq!(installed, Err(Problem::BadChip), "word {word}");
    }
}
