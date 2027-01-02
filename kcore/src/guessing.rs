#[derive(Clone, Copy, Debug)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Identity {
    pub main: u64,
    pub features: u64,
    pub memory_features: u64,
    pub instructions: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    NotNeeded,
    ReplaceHistory { rounds: u8 },
    ClearHistory,
}

const ARM: u64 = 0x41;
const CORTEX_A53: u64 = 0xD03;
const CORTEX_A55: u64 = 0xD05;
const CORTEX_A76: u64 = 0xD0B;
const CORTEX_A77: u64 = 0xD0D;
const CORTEX_A78: u64 = 0xD41;
const CORTEX_X1: u64 = 0xD44;
const CORTEX_A710: u64 = 0xD47;
const CORTEX_X2: u64 = 0xD48;
const CORTEX_A715: u64 = 0xD4D;
const CORTEX_X3: u64 = 0xD4E;

const fn field(register: u64, lowest_bit: u32) -> u64 {
    (register >> lowest_bit) & 0xF
}

impl Identity {
    const fn model(self) -> Option<u64> {
        if (self.main >> 24) & 0xFF == ARM {
            Some((self.main >> 4) & 0xFFF)
        } else {
            None
        }
    }

    const fn never_shows_kernel_memory_to_users(self) -> bool {
        field(self.features, 60) != 0
    }

    const fn keeps_guesses_of_programs_apart(self) -> bool {
        field(self.features, 56) != 0
    }

    const fn forgets_history_on_entry(self) -> bool {
        field(self.memory_features, 60) != 0
    }

    const fn can_clear_history(self) -> bool {
        field(self.instructions, 28) != 0
    }
}

#[must_use]
pub const fn protection_for(
    processor: Identity,
    kernel_has_own_tables: bool,
) -> Option<Protection> {
    let model = processor.model();
    if let Some(CORTEX_A53 | CORTEX_A55) = model {
        return Some(Protection::NotNeeded);
    }
    let hides_kernel_memory =
        kernel_has_own_tables || processor.never_shows_kernel_memory_to_users();
    if !hides_kernel_memory || !processor.keeps_guesses_of_programs_apart() {
        return None;
    }
    if processor.forgets_history_on_entry() {
        return Some(Protection::NotNeeded);
    }
    if processor.can_clear_history() {
        return Some(Protection::ClearHistory);
    }
    let rounds = match model {
        Some(CORTEX_A76 | CORTEX_A77) => 24,
        Some(CORTEX_A78 | CORTEX_X1 | CORTEX_X2 | CORTEX_A710) => 32,
        Some(CORTEX_A715) => 38,
        Some(CORTEX_X3) => 132,
        _ => return None,
    };
    Some(Protection::ReplaceHistory { rounds })
}
