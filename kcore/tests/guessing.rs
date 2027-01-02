use choscormobile_kcore::guessing::{Identity, Protection, protection_for};

const KEEPS_KERNEL_MEMORY_HIDDEN: u64 = 1 << 60;
const KEEPS_PROGRAMS_APART: u64 = 1 << 56;
const SAFE_FEATURES: u64 = KEEPS_KERNEL_MEMORY_HIDDEN | KEEPS_PROGRAMS_APART;
const FORGETS_HISTORY: u64 = 1 << 60;
const CAN_CLEAR_HISTORY: u64 = 1 << 28;
const CORTEX_A53: u64 = 0x410F_D034;
const CORTEX_A55: u64 = 0x412F_D050;
const CORTEX_A57: u64 = 0x411F_D070;
const CORTEX_A75: u64 = 0x410F_D0A0;
const CORTEX_A76: u64 = 0x414F_D0B1;
const CORTEX_A710: u64 = 0x412F_D470;
const SOMEONE_ELSES_A76_NUMBER: u64 = 0x514F_D0B1;

const fn processor(main: u64, features: u64) -> Identity {
    Identity {
        main,
        features,
        memory_features: 0,
        instructions: 0,
    }
}

#[test]
fn simple_processors_need_nothing() {
    for main in [CORTEX_A53, CORTEX_A55] {
        assert_eq!(
            protection_for(processor(main, 0), false),
            Some(Protection::NotNeeded)
        );
    }
}

#[test]
fn known_processors_get_the_rounds_that_arm_asks_for() {
    for (main, rounds) in [(CORTEX_A76, 24), (CORTEX_A710, 32)] {
        assert_eq!(
            protection_for(processor(main, SAFE_FEATURES), false),
            Some(Protection::ReplaceHistory { rounds })
        );
    }
}

#[test]
fn what_the_processor_does_itself_comes_first() {
    let plain = processor(CORTEX_A76, SAFE_FEATURES);
    let clears = Identity {
        instructions: CAN_CLEAR_HISTORY,
        ..plain
    };
    assert_eq!(
        protection_for(clears, false),
        Some(Protection::ClearHistory)
    );
    let forgets = Identity {
        memory_features: FORGETS_HISTORY,
        ..clears
    };
    assert_eq!(protection_for(forgets, false), Some(Protection::NotNeeded));
}

#[test]
fn processors_that_leak_or_that_nobody_checked_are_refused() {
    for refused in [
        processor(CORTEX_A57, 0),
        processor(CORTEX_A75, 0),
        processor(CORTEX_A75, SAFE_FEATURES),
        processor(CORTEX_A76, KEEPS_KERNEL_MEMORY_HIDDEN),
        processor(CORTEX_A76, KEEPS_PROGRAMS_APART),
        processor(SOMEONE_ELSES_A76_NUMBER, SAFE_FEATURES),
        processor(0, SAFE_FEATURES),
    ] {
        assert_eq!(protection_for(refused, false), None);
    }
}

#[test]
fn own_tables_for_the_kernel_help_only_against_reading_its_memory() {
    let shows_memory = processor(CORTEX_A76, KEEPS_PROGRAMS_APART);
    assert_eq!(
        protection_for(shows_memory, true),
        Some(Protection::ReplaceHistory { rounds: 24 })
    );
    for refused in [
        processor(CORTEX_A75, 0),
        processor(CORTEX_A76, 0),
        processor(CORTEX_A75, SAFE_FEATURES),
    ] {
        assert_eq!(protection_for(refused, true), None);
    }
}
