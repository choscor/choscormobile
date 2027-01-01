use crate::board;
use crate::programs::{ATTACKER, CONSOLE, ECHO, Program, REFEREE};
use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::paging::PhysicalPage;

pub const PROCESSES: usize = ATTACKERS + 3;

const ATTACKERS: usize = 15;
const CONSOLE_PROCESS: usize = 0;
const ECHO_PROCESS: usize = 1;
const FIRST_ATTACKER_PROCESS: usize = 2;
const REFEREE_PROCESS: usize = FIRST_ATTACKER_PROCESS + ATTACKERS;

const REFEREE_RIGHTS: usize = 4 + 2 * ATTACKERS;
const CONSOLE_DEVICE_ADDRESS: u64 = 0x1000_0000;
const SMALL_QUOTA: u16 = 32;
const REFEREE_QUOTA: u16 = 128;

pub struct DeviceWindow {
    pub address: u64,
    pub device: PhysicalPage,
}

pub struct Entry {
    pub name: &'static str,
    pub program: &'static Program,
    pub argument: u64,
    pub quota: u16,
    pub device: Option<DeviceWindow>,
    pub granted: &'static [Capability],
}

pub static MANIFEST: [Entry; PROCESSES] = every_entry();

static SERVICE_RIGHTS: [[Capability; 1]; PROCESSES] = every_service_right();
static RIGHTS_OF_REFEREE: [Capability; REFEREE_RIGHTS] = every_referee_right();

const fn every_entry() -> [Entry; PROCESSES] {
    let mut entries = [const { service("attacker", &ATTACKER, 0) }; PROCESSES];
    let mut number = 0;
    while number < ATTACKERS {
        let process = FIRST_ATTACKER_PROCESS + number;
        entries[process].argument = number as u64;
        entries[process].granted = &SERVICE_RIGHTS[process];
        number += 1;
    }
    entries[CONSOLE_PROCESS] = Entry {
        device: Some(DeviceWindow {
            address: CONSOLE_DEVICE_ADDRESS,
            device: board::SERIAL_PORT,
        }),
        ..service("console", &CONSOLE, CONSOLE_PROCESS)
    };
    entries[ECHO_PROCESS] = service("echo", &ECHO, ECHO_PROCESS);
    entries[REFEREE_PROCESS] = Entry {
        name: "referee",
        program: &REFEREE,
        argument: 0,
        quota: REFEREE_QUOTA,
        device: None,
        granted: &RIGHTS_OF_REFEREE,
    };
    entries
}

const fn service(name: &'static str, program: &'static Program, process: usize) -> Entry {
    Entry {
        name,
        program,
        argument: 0,
        quota: SMALL_QUOTA,
        device: None,
        granted: &SERVICE_RIGHTS[process],
    }
}

const fn every_service_right() -> [[Capability; 1]; PROCESSES] {
    let mut rights = [[Capability::Empty]; PROCESSES];
    let mut process = 0;
    while process < PROCESSES {
        rights[process] = [Capability::Receive {
            endpoint: endpoint_of(process),
        }];
        process += 1;
    }
    rights
}

const fn every_referee_right() -> [Capability; REFEREE_RIGHTS] {
    let mut rights = [Capability::Empty; REFEREE_RIGHTS];
    rights[0] = send_to(CONSOLE_PROCESS);
    rights[1] = Capability::PowerOff;
    rights[2] = send_to(ECHO_PROCESS);
    rights[REFEREE_RIGHTS - 1] = Capability::Receive {
        endpoint: endpoint_of(REFEREE_PROCESS),
    };
    let mut number = 0;
    while number < ATTACKERS {
        let attacker = FIRST_ATTACKER_PROCESS + number;
        rights[3 + number] = send_to(attacker);
        rights[3 + ATTACKERS + number] = Capability::Supervise {
            process: ProcessId::from_index(attacker),
        };
        number += 1;
    }
    rights
}

const fn endpoint_of(process: usize) -> EndpointId {
    EndpointId::from_index(process)
}

const fn send_to(process: usize) -> Capability {
    Capability::Send {
        endpoint: endpoint_of(process),
        badge: Badge(0),
    }
}
