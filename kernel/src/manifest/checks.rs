use super::{
    CONSOLE_PROCESS, DISPLAY_PROCESS, DRAWING, DRAWING_TO_WRITE, Entry, Region, SCREEN_PIXELS,
    SERVICES, TOUCH_DESCRIPTORS, TOUCH_EVENTS, TOUCH_PROCESS, TOUCH_RECYCLED, View, ViewAccess,
    console, display, receive_at, send_to, service, touch,
};
use crate::programs::{ATTACKER, ECHO, REFEREE};
use choscormobile_kcore::capability::{Capability, ProcessId};

pub const PROCESSES: usize = FIRST_ATTACKER_PROCESS + ATTACKERS + 1;

const ATTACKERS: usize = 17;
const ECHO_PROCESS: usize = SERVICES;
const FIRST_ATTACKER_PROCESS: usize = SERVICES + 1;
const REFEREE_PROCESS: usize = PROCESSES - 1;
const REFEREE_RIGHTS: usize = 6 + 2 * ATTACKERS;
const REFEREE_QUOTA: u16 = 128;

const SHARED_REGION: Region = Region::after(TOUCH_DESCRIPTORS, 2);
const PRIVATE_REGION: Region = Region::after(SHARED_REGION, 1);
const SHARED_VIEW_ADDRESS: u64 = 0x6000_0000;
const PRIVATE_VIEW_ADDRESS: u64 = 0x6010_0000;

pub static SHARED_REGIONS: [Region; 7] = [
    DRAWING,
    SCREEN_PIXELS,
    TOUCH_EVENTS,
    TOUCH_RECYCLED,
    TOUCH_DESCRIPTORS,
    SHARED_REGION,
    PRIVATE_REGION,
];

static VIEWS_OF_REFEREE: [View; 3] = [
    DRAWING_TO_WRITE,
    View {
        address: SHARED_VIEW_ADDRESS,
        region: SHARED_REGION,
        access: ViewAccess::ReadWrite,
    },
    View {
        address: PRIVATE_VIEW_ADDRESS,
        region: PRIVATE_REGION,
        access: ViewAccess::ReadWrite,
    },
];
static READ_ONLY_VIEW: [View; 1] = [View {
    address: SHARED_VIEW_ADDRESS,
    region: SHARED_REGION,
    access: ViewAccess::ReadOnly,
}];

pub static MANIFEST: [Entry; PROCESSES] = every_entry();

static RECEIVE_RIGHTS: [[Capability; 1]; PROCESSES] = every_receive_right();
static RIGHTS_OF_REFEREE: [Capability; REFEREE_RIGHTS] = every_referee_right();

const fn every_entry() -> [Entry; PROCESSES] {
    let mut entries = [const { service("attacker", &ATTACKER, &[]) }; PROCESSES];
    let mut number = 0;
    while number < ATTACKERS {
        let process = FIRST_ATTACKER_PROCESS + number;
        entries[process].argument = number as u64;
        entries[process].views = &READ_ONLY_VIEW;
        entries[process].granted = &RECEIVE_RIGHTS[process];
        number += 1;
    }
    entries[CONSOLE_PROCESS] = console();
    entries[DISPLAY_PROCESS] = display();
    entries[TOUCH_PROCESS] = touch();
    entries[ECHO_PROCESS] = Entry {
        views: &READ_ONLY_VIEW,
        ..service("echo", &ECHO, &RECEIVE_RIGHTS[ECHO_PROCESS])
    };
    entries[REFEREE_PROCESS] = Entry {
        quota: REFEREE_QUOTA,
        views: &VIEWS_OF_REFEREE,
        ..service("referee", &REFEREE, &RIGHTS_OF_REFEREE)
    };
    entries
}

const fn every_receive_right() -> [[Capability; 1]; PROCESSES] {
    let mut rights = [[Capability::Empty]; PROCESSES];
    let mut process = 0;
    while process < PROCESSES {
        rights[process] = [receive_at(process)];
        process += 1;
    }
    rights
}

const fn every_referee_right() -> [Capability; REFEREE_RIGHTS] {
    let mut rights = [Capability::Empty; REFEREE_RIGHTS];
    rights[0] = send_to(CONSOLE_PROCESS);
    rights[1] = Capability::PowerOff;
    rights[2] = send_to(ECHO_PROCESS);
    rights[3] = send_to(DISPLAY_PROCESS);
    rights[4] = send_to(TOUCH_PROCESS);
    rights[REFEREE_RIGHTS - 1] = receive_at(REFEREE_PROCESS);
    let mut number = 0;
    while number < ATTACKERS {
        let attacker = FIRST_ATTACKER_PROCESS + number;
        rights[5 + number] = send_to(attacker);
        rights[5 + ATTACKERS + number] = Capability::Supervise {
            process: ProcessId::from_index(attacker),
        };
        number += 1;
    }
    rights
}
