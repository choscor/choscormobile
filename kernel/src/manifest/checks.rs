use super::{
    BUTTON_PROCESS, CONSOLE_PROCESS, DISK_DATA, DISK_PROCESS, DISPLAY_PROCESS, DRAWING_TO_WRITE,
    Entry, NET_RECEIVED, NET_TO_SEND, NETWORK_PROCESS, Region, SERVICES, SHARED_BY_SERVICES,
    SOUND_SAMPLES, SPEAKER_PROCESS, TOUCH_PROCESS, URGENCY_OF_APPS, URGENCY_OF_SERVICES, View,
    ViewAccess, button, console, delivery_in, disk, display, endpoint_of, network, print_as,
    receive_at, send_to, service, speaker, touch, with_regions_of_services,
};
use crate::programs::{ATTACKER, ECHO, REFEREE};
use choscormobile_kcore::capability::{Capability, ProcessId};
use choscormobile_kcore::cores::Pace;
use choscormobile_kcore::system::Urgency;

pub const PROCESSES: usize = FIRST_ATTACKER_PROCESS + ATTACKERS + 1;

const ATTACKERS: usize = 20;
const KEEPS_EVERYONE_WAITING: usize = 18;
const ECHO_PROCESS: usize = SERVICES;
const SPARE_PROCESS: usize = SERVICES + 1;
const FIRST_ATTACKER_PROCESS: usize = SERVICES + 2;
const REFEREE_PROCESS: usize = PROCESSES - 1;
const REFEREE_RIGHTS: usize = 14 + 2 * ATTACKERS;
const REFEREE_QUOTA: u16 = 128;
const URGENCY_OF_REFEREE: Urgency = Urgency(1);

const SHARED_REGION: Region = Region::after(SOUND_SAMPLES, 2);
const PRIVATE_REGION: Region = Region::after(SHARED_REGION, 1);
const SPARE_REGION: Region = Region::after(PRIVATE_REGION, 1);
const DELIVERY_REGION: Region = Region::after(SPARE_REGION, 2);
const SHARED_VIEW_ADDRESS: u64 = 0x6000_0000;
const PRIVATE_VIEW_ADDRESS: u64 = 0x6010_0000;
const DISK_DATA_ADDRESS: u64 = 0x6410_0000;
const NET_RECEIVED_ADDRESS: u64 = 0x6C10_0000;
const NET_TO_SEND_ADDRESS: u64 = 0x6C20_0000;
const SPARE_VIEW_ADDRESS: u64 = 0x6020_0000;

pub const DELIVERY: Option<Region> = Some(DELIVERY_REGION);

pub static SHARED_REGIONS: [Region; SHARED_BY_SERVICES + 4] =
    with_regions_of_services([SHARED_REGION, PRIVATE_REGION, SPARE_REGION, DELIVERY_REGION]);

static RIGHTS_OF_NETWORK_HERE: [Capability; 2] =
    [receive_at(NETWORK_PROCESS), send_to(REFEREE_PROCESS)];
static VIEWS_OF_REFEREE: [View; 8] = [
    View {
        address: NET_RECEIVED_ADDRESS,
        region: NET_RECEIVED,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: false,
    },
    View {
        address: NET_TO_SEND_ADDRESS,
        region: NET_TO_SEND,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    delivery_in(DELIVERY_REGION),
    DRAWING_TO_WRITE,
    View {
        address: DISK_DATA_ADDRESS,
        region: DISK_DATA,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: SHARED_VIEW_ADDRESS,
        region: SHARED_REGION,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: PRIVATE_VIEW_ADDRESS,
        region: PRIVATE_REGION,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: SPARE_VIEW_ADDRESS,
        region: SPARE_REGION,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static VIEWS_OF_SPARE: [View; 2] = [
    SHARED_VIEW_TO_READ,
    View {
        address: SPARE_VIEW_ADDRESS,
        region: SPARE_REGION,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: true,
    },
];
static READ_ONLY_VIEW: [View; 1] = [SHARED_VIEW_TO_READ];
const SHARED_VIEW_TO_READ: View = View {
    address: SHARED_VIEW_ADDRESS,
    region: SHARED_REGION,
    access: ViewAccess::ReadOnly,
    is_cleared_on_start: false,
};

pub static MANIFEST: [Entry; PROCESSES] = every_entry();

static RECEIVE_RIGHTS: [[Capability; 1]; PROCESSES] = every_receive_right();
static RIGHTS_OF_REFEREE: [Capability; REFEREE_RIGHTS] = every_referee_right();

const fn every_entry() -> [Entry; PROCESSES] {
    let mut entries = [const { service("attacker", &ATTACKER, &[]) }; PROCESSES];
    let mut number = 0;
    while number < ATTACKERS {
        let process = FIRST_ATTACKER_PROCESS + number;
        entries[process].argument = number as u64;
        entries[process].urgency = if number == KEEPS_EVERYONE_WAITING {
            URGENCY_OF_SERVICES
        } else {
            URGENCY_OF_APPS
        };
        entries[process].views = &READ_ONLY_VIEW;
        entries[process].granted = &RECEIVE_RIGHTS[process];
        number += 1;
    }
    entries[CONSOLE_PROCESS] = console();
    entries[DISPLAY_PROCESS] = display();
    entries[TOUCH_PROCESS] = touch();
    entries[BUTTON_PROCESS] = button();
    entries[DISK_PROCESS] = disk();
    entries[SPEAKER_PROCESS] = speaker();
    entries[NETWORK_PROCESS] = Entry {
        granted: &RIGHTS_OF_NETWORK_HERE,
        ..network()
    };
    entries[ECHO_PROCESS] = Entry {
        urgency: URGENCY_OF_APPS,
        views: &READ_ONLY_VIEW,
        ..service("echo", &ECHO, &RECEIVE_RIGHTS[ECHO_PROCESS])
    };
    entries[SPARE_PROCESS] = Entry {
        urgency: URGENCY_OF_APPS,
        views: &VIEWS_OF_SPARE,
        starts_stopped: true,
        reports_to: Some(endpoint_of(REFEREE_PROCESS)),
        ..service("spare", &ECHO, &RECEIVE_RIGHTS[SPARE_PROCESS])
    };
    entries[REFEREE_PROCESS] = Entry {
        urgency: URGENCY_OF_REFEREE,
        pace: Pace::Swift,
        guaranteed: REFEREE_QUOTA,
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
    rights[0] = print_as(REFEREE_PROCESS);
    rights[1] = Capability::PowerOff;
    rights[2] = send_to(ECHO_PROCESS);
    rights[3] = send_to(DISPLAY_PROCESS);
    rights[4] = send_to(TOUCH_PROCESS);
    rights[5] = send_to(SPARE_PROCESS);
    rights[6] = supervise(SPARE_PROCESS);
    rights[7] = send_to(DISK_PROCESS);
    rights[8] = supervise(DISK_PROCESS);
    rights[REFEREE_RIGHTS - 5] = receive_at(REFEREE_PROCESS);
    rights[REFEREE_RIGHTS - 4] = send_to(BUTTON_PROCESS);
    rights[REFEREE_RIGHTS - 3] = send_to(SPEAKER_PROCESS);
    rights[REFEREE_RIGHTS - 2] = send_to(NETWORK_PROCESS);
    rights[REFEREE_RIGHTS - 1] = supervise(NETWORK_PROCESS);
    let mut number = 0;
    while number < ATTACKERS {
        let attacker = FIRST_ATTACKER_PROCESS + number;
        rights[9 + number] = send_to(attacker);
        rights[9 + ATTACKERS + number] = supervise(attacker);
        number += 1;
    }
    rights
}

const fn supervise(process: usize) -> Capability {
    Capability::Supervise {
        process: ProcessId::from_index(process),
    }
}
