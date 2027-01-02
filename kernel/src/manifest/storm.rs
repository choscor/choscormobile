use super::{
    BUTTON_PROCESS, CONSOLE_PROCESS, DISK_PROCESS, DISPLAY_PROCESS, Entry, NETWORK_PROCESS, Region,
    SERVICES, SHARED_BY_SERVICES, SPEAKER_PROCESS, TOUCH_PROCESS, URGENCY_OF_APPS, button, console,
    disk, display, endpoint_of, network, print_as, receive_at, send_to, service, speaker, touch,
    with_regions_of_services,
};
use crate::programs::{WATCHER, WILD};
use choscormobile_kcore::capability::{Capability, ProcessId};
use choscormobile_kcore::cores::Pace;
use choscormobile_kcore::system::Urgency;

pub const PROCESSES: usize = FIRST_WILD_PROCESS + WILD_PROCESSES + 1;

const FIRST_WILD_PROCESS: usize = SERVICES;
const WILD_PROCESSES: usize = 6;
const WATCHER_PROCESS: usize = PROCESSES - 1;
const WATCHER_RIGHTS: usize = 6 + WILD_PROCESSES;
const RIGHTS_PER_WILD: usize = 9;
const URGENCY_OF_WATCHER: Urgency = Urgency(1);

pub const DELIVERY: Option<Region> = None;

pub static SHARED_REGIONS: [Region; SHARED_BY_SERVICES] = with_regions_of_services([]);

static RIGHTS_OF_WILD: [[Capability; RIGHTS_PER_WILD]; WILD_PROCESSES] = every_wild_right();
static RIGHTS_OF_WATCHER: [Capability; WATCHER_RIGHTS] = every_watcher_right();

pub static MANIFEST: [Entry; PROCESSES] = every_entry();

const fn every_entry() -> [Entry; PROCESSES] {
    let mut entries = [const { service("wild", &WILD, &[]) }; PROCESSES];
    let mut number = 0;
    while number < WILD_PROCESSES {
        let process = FIRST_WILD_PROCESS + number;
        entries[process].argument = number as u64;
        entries[process].urgency = URGENCY_OF_APPS;
        if number % 2 == 1 {
            entries[process].pace = Pace::Swift;
        }
        entries[process].granted = &RIGHTS_OF_WILD[number];
        entries[process].reports_to = Some(endpoint_of(WATCHER_PROCESS));
        number += 1;
    }
    entries[CONSOLE_PROCESS] = console();
    entries[DISPLAY_PROCESS] = display();
    entries[TOUCH_PROCESS] = touch();
    entries[BUTTON_PROCESS] = button();
    entries[DISK_PROCESS] = disk();
    entries[NETWORK_PROCESS] = network();
    entries[SPEAKER_PROCESS] = speaker();
    entries[WATCHER_PROCESS] = Entry {
        urgency: URGENCY_OF_WATCHER,
        ..service("watcher", &WATCHER, &RIGHTS_OF_WATCHER)
    };
    entries
}

const fn every_wild_right() -> [[Capability; RIGHTS_PER_WILD]; WILD_PROCESSES] {
    let mut rights = [[Capability::Empty; RIGHTS_PER_WILD]; WILD_PROCESSES];
    let mut number = 0;
    while number < WILD_PROCESSES {
        let next = FIRST_WILD_PROCESS + (number + 1) % WILD_PROCESSES;
        let after_next = FIRST_WILD_PROCESS + (number + 2) % WILD_PROCESSES;
        rights[number] = [
            receive_at(FIRST_WILD_PROCESS + number),
            send_to(next),
            send_to(after_next),
            supervise(next),
            send_to(WATCHER_PROCESS),
            send_to(DISPLAY_PROCESS),
            send_to(TOUCH_PROCESS),
            send_to(DISK_PROCESS),
            send_to(FIRST_WILD_PROCESS + number),
        ];
        number += 1;
    }
    rights
}

const fn every_watcher_right() -> [Capability; WATCHER_RIGHTS] {
    let mut rights = [Capability::Empty; WATCHER_RIGHTS];
    rights[0] = print_as(WATCHER_PROCESS);
    rights[1] = Capability::PowerOff;
    rights[2] = receive_at(WATCHER_PROCESS);
    rights[3] = send_to(DISPLAY_PROCESS);
    rights[4] = send_to(TOUCH_PROCESS);
    rights[5] = send_to(DISK_PROCESS);
    let mut number = 0;
    while number < WILD_PROCESSES {
        rights[6 + number] = supervise(FIRST_WILD_PROCESS + number);
        number += 1;
    }
    rights
}

const fn supervise(process: usize) -> Capability {
    Capability::Supervise {
        process: ProcessId::from_index(process),
    }
}
