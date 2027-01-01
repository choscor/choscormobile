use crate::board;
use crate::programs::{ATTACKER, CONSOLE, DISPLAY, ECHO, Program, REFEREE, TOUCH_DRIVER};
use crate::screen;
use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::paging::{PAGE_SIZE, PhysicalPage, UserAccess};

pub const PROCESSES: usize = ATTACKERS + 5;

const ATTACKERS: usize = 17;
const CONSOLE_PROCESS: usize = 0;
const ECHO_PROCESS: usize = 1;
const DISPLAY_PROCESS: usize = 2;
const TOUCH_PROCESS: usize = 3;
const FIRST_ATTACKER_PROCESS: usize = 4;
const REFEREE_PROCESS: usize = FIRST_ATTACKER_PROCESS + ATTACKERS;

const REFEREE_RIGHTS: usize = 6 + 2 * ATTACKERS;
const CONSOLE_DEVICE_ADDRESS: u64 = 0x1000_0000;
const SMALL_QUOTA: u16 = 32;
const SMALL_STACK_PAGES: usize = 4;
const REFEREE_QUOTA: u16 = 128;

pub struct DeviceWindow {
    pub address: u64,
    pub device: PhysicalPage,
}

#[derive(Clone, Copy)]
pub struct Region {
    start: u64,
    page_count: u64,
}

impl Region {
    const fn first(page_count: u64) -> Self {
        Self::at(board::SHARED_MEMORY_START, page_count)
    }

    const fn after(previous: Self, page_count: u64) -> Self {
        Self::at(previous.end(), page_count)
    }

    const fn at(start: u64, page_count: u64) -> Self {
        let region = Self { start, page_count };
        assert!(region.end() <= board::SHARED_MEMORY_END);
        region
    }

    const fn end(self) -> u64 {
        self.start + self.page_count * PAGE_SIZE
    }

    pub const fn first_page(&self) -> PhysicalPage {
        PhysicalPage::new(self.start).expect("a region is page-aligned")
    }

    pub fn pages(&self) -> impl Iterator<Item = PhysicalPage> + use<> {
        let start = self.start;
        (0..self.page_count).map(move |page| {
            PhysicalPage::new(start + page * PAGE_SIZE).expect("a region is page-aligned")
        })
    }
}

#[derive(Clone, Copy)]
pub enum ViewAccess {
    ReadOnly,
    ReadWrite,
}

impl ViewAccess {
    pub const fn to_user_access(self) -> UserAccess {
        match self {
            Self::ReadOnly => UserAccess::ReadOnly,
            Self::ReadWrite => UserAccess::ReadWrite,
        }
    }
}

pub struct View {
    pub address: u64,
    pub region: Region,
    pub access: ViewAccess,
}

const SHARED_REGION: Region = Region::first(2);
const PRIVATE_REGION: Region = Region::after(SHARED_REGION, 1);
const DRAWING: Region = Region::after(PRIVATE_REGION, SCREEN_PAGES);
pub const SCREEN_PIXELS: Region = Region::after(DRAWING, SCREEN_PAGES);
pub const TOUCH_EVENTS: Region = Region::after(SCREEN_PIXELS, 1);
pub const TOUCH_RECYCLED: Region = Region::after(TOUCH_EVENTS, 1);
pub const TOUCH_DESCRIPTORS: Region = Region::after(TOUCH_RECYCLED, 1);
pub const TOUCH_ENDPOINT: EndpointId = endpoint_of(TOUCH_PROCESS);
const TOUCH_EVENTS_ADDRESS: u64 = 0x6300_0000;
const TOUCH_RECYCLED_ADDRESS: u64 = 0x6300_1000;
const SCREEN_PAGES: u64 = screen::BYTES.div_ceil(PAGE_SIZE);
const DRAWING_ADDRESS: u64 = 0x6100_0000;
const SCREEN_PIXELS_ADDRESS: u64 = 0x6200_0000;
const SHARED_VIEW_ADDRESS: u64 = 0x6000_0000;
const PRIVATE_VIEW_ADDRESS: u64 = 0x6010_0000;

pub static SHARED_REGIONS: [Region; 7] = [
    SHARED_REGION,
    PRIVATE_REGION,
    DRAWING,
    SCREEN_PIXELS,
    TOUCH_EVENTS,
    TOUCH_RECYCLED,
    TOUCH_DESCRIPTORS,
];

static VIEWS_OF_REFEREE: [View; 3] = [
    View {
        address: DRAWING_ADDRESS,
        region: DRAWING,
        access: ViewAccess::ReadWrite,
    },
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
static VIEWS_OF_DISPLAY: [View; 2] = [
    View {
        address: DRAWING_ADDRESS,
        region: DRAWING,
        access: ViewAccess::ReadOnly,
    },
    View {
        address: SCREEN_PIXELS_ADDRESS,
        region: SCREEN_PIXELS,
        access: ViewAccess::ReadWrite,
    },
];
static VIEWS_OF_TOUCH: [View; 2] = [
    View {
        address: TOUCH_EVENTS_ADDRESS,
        region: TOUCH_EVENTS,
        access: ViewAccess::ReadOnly,
    },
    View {
        address: TOUCH_RECYCLED_ADDRESS,
        region: TOUCH_RECYCLED,
        access: ViewAccess::ReadWrite,
    },
];
static RIGHTS_OF_TOUCH: [Capability; 2] = [
    Capability::Receive {
        endpoint: TOUCH_ENDPOINT,
    },
    send_to(REFEREE_PROCESS),
];
static READ_ONLY_VIEW: [View; 1] = [View {
    address: SHARED_VIEW_ADDRESS,
    region: SHARED_REGION,
    access: ViewAccess::ReadOnly,
}];

pub struct Entry {
    pub name: &'static str,
    pub program: &'static Program,
    pub argument: u64,
    pub quota: u16,
    pub stack_pages: usize,
    pub device: Option<DeviceWindow>,
    pub views: &'static [View],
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
        entries[process].views = &READ_ONLY_VIEW;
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
    entries[ECHO_PROCESS] = Entry {
        views: &READ_ONLY_VIEW,
        ..service("echo", &ECHO, ECHO_PROCESS)
    };
    entries[DISPLAY_PROCESS] = Entry {
        views: &VIEWS_OF_DISPLAY,
        ..service("display", &DISPLAY, DISPLAY_PROCESS)
    };
    entries[TOUCH_PROCESS] = Entry {
        views: &VIEWS_OF_TOUCH,
        granted: &RIGHTS_OF_TOUCH,
        ..service("touch", &TOUCH_DRIVER, TOUCH_PROCESS)
    };
    entries[REFEREE_PROCESS] = Entry {
        name: "referee",
        program: &REFEREE,
        argument: 0,
        quota: REFEREE_QUOTA,
        stack_pages: SMALL_STACK_PAGES,
        device: None,
        views: &VIEWS_OF_REFEREE,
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
        stack_pages: SMALL_STACK_PAGES,
        device: None,
        views: &[],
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
    rights[3] = send_to(DISPLAY_PROCESS);
    rights[4] = send_to(TOUCH_PROCESS);
    rights[REFEREE_RIGHTS - 1] = Capability::Receive {
        endpoint: endpoint_of(REFEREE_PROCESS),
    };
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

const fn endpoint_of(process: usize) -> EndpointId {
    EndpointId::from_index(process)
}

const fn send_to(process: usize) -> Capability {
    Capability::Send {
        endpoint: endpoint_of(process),
        badge: Badge(0),
    }
}
