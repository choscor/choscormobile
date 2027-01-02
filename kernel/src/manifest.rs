use crate::board;
use crate::memory::moved;
use crate::programs::{
    BUTTON_DRIVER, CONSOLE, DISK_DRIVER, DISPLAY, NETWORK_DRIVER, Program, SPEAKER, TOUCH_DRIVER,
};
use crate::screen;
use choscormobile_disk::layout as disk_layout;
use choscormobile_kcore::capability::{Badge, Capability, EndpointId};
use choscormobile_kcore::cores::Pace;
use choscormobile_kcore::paging::{PAGE_SIZE, PhysicalPage, UserAccess};
use choscormobile_kcore::system::Urgency;
use choscormobile_netcard::layout as net_layout;
use choscormobile_sound::layout as sound_layout;

#[cfg(feature = "app")]
mod app;
#[cfg(not(any(
    feature = "app",
    feature = "storage",
    feature = "storm",
    feature = "internet",
    feature = "encryption"
)))]
mod checks;
#[cfg(all(
    feature = "encryption",
    not(any(
        feature = "app",
        feature = "storage",
        feature = "storm",
        feature = "internet"
    ))
))]
mod encryption;
#[cfg(all(
    feature = "internet",
    not(any(feature = "app", feature = "storage", feature = "storm"))
))]
mod internet;
#[cfg(any(
    feature = "app",
    all(
        any(feature = "internet", feature = "encryption"),
        not(any(feature = "storage", feature = "storm"))
    )
))]
mod netbox;
mod rules;
#[cfg(all(feature = "storage", not(feature = "app")))]
mod storage;
#[cfg(all(feature = "storm", not(any(feature = "app", feature = "storage"))))]
mod storm;
#[cfg(any(
    feature = "app",
    all(
        feature = "encryption",
        not(any(feature = "storage", feature = "storm", feature = "internet"))
    )
))]
mod tlsbox;

#[cfg(feature = "app")]
mod webbox;

#[cfg(feature = "app")]
pub use app::{DELIVERY, MANIFEST, PROCESSES, SHARED_REGIONS};
#[cfg(not(any(
    feature = "app",
    feature = "storage",
    feature = "storm",
    feature = "internet",
    feature = "encryption"
)))]
pub use checks::{DELIVERY, MANIFEST, PROCESSES, SHARED_REGIONS};
#[cfg(all(
    feature = "encryption",
    not(any(
        feature = "app",
        feature = "storage",
        feature = "storm",
        feature = "internet"
    ))
))]
pub use encryption::{DELIVERY, MANIFEST, PROCESSES, SHARED_REGIONS};
#[cfg(all(
    feature = "internet",
    not(any(feature = "app", feature = "storage", feature = "storm"))
))]
pub use internet::{DELIVERY, MANIFEST, PROCESSES, SHARED_REGIONS};
#[cfg(all(feature = "storage", not(feature = "app")))]
pub use storage::{DELIVERY, MANIFEST, PROCESSES, SHARED_REGIONS};
#[cfg(all(feature = "storm", not(any(feature = "app", feature = "storage"))))]
pub use storm::{DELIVERY, MANIFEST, PROCESSES, SHARED_REGIONS};

pub const CONSOLE_PROCESS: usize = 0;
const DISPLAY_PROCESS: usize = 1;
const TOUCH_PROCESS: usize = 2;
const DISK_PROCESS: usize = 3;
const BUTTON_PROCESS: usize = 4;
const SPEAKER_PROCESS: usize = 5;
const NETWORK_PROCESS: usize = 6;
const SERVICES: usize = 7;
const OWNER_PROCESS: usize = PROCESSES - 1;

const URGENCY_OF_APPS: Urgency = Urgency(0);
const URGENCY_OF_SERVICES: Urgency = Urgency(2);

pub static URGENCIES: [Urgency; PROCESSES] = every_urgency();

const fn every_urgency() -> [Urgency; PROCESSES] {
    let mut urgencies = [URGENCY_OF_APPS; PROCESSES];
    let mut process = 0;
    while process < PROCESSES {
        urgencies[process] = MANIFEST[process].urgency;
        process += 1;
    }
    urgencies
}

const CONSOLE_DEVICE_ADDRESS: u64 = 0x1000_0000;
const BUTTON_DEVICE_ADDRESS: u64 = 0x1000_1000;
pub const MARKS_ADDRESS: u64 = 0x1000_2000;
pub const RUNNING_VERSION: u64 = u64::MAX;
pub const OTHER_MARKS_ADDRESS: u64 = 0x1000_3000;
pub const OTHER_SYSTEM_ADDRESS: u64 = 0x1100_0000;
const SMALL_QUOTA: u16 = 32;
const SMALL_STACK_PAGES: usize = 4;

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

    #[cfg(feature = "app")]
    const fn part(self, first_page: u64, page_count: u64) -> Self {
        assert!(first_page + page_count <= self.page_count);
        Self::at(self.start + first_page * PAGE_SIZE, page_count)
    }

    const fn end(self) -> u64 {
        self.start + self.page_count * PAGE_SIZE
    }

    pub const fn page_count(self) -> u64 {
        self.page_count
    }

    pub fn split_first_page(self) -> (PhysicalPage, Self) {
        let rest = Self::at(self.start + PAGE_SIZE, self.page_count - 1);
        (self.first_page(), rest)
    }

    pub fn first_page(&self) -> PhysicalPage {
        moved(PhysicalPage::new(self.start).expect("a region is page-aligned"))
    }

    pub fn pages(&self) -> impl Iterator<Item = PhysicalPage> + use<> {
        let start = self.first_page().address();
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
    pub is_cleared_on_start: bool,
}

const DRAWING: Region = Region::first(SCREEN_PAGES);
pub const SCREEN_PIXELS: Region = Region::after(DRAWING, SCREEN_PAGES);
pub const TOUCH_EVENTS: Region = Region::after(SCREEN_PIXELS, 1);
pub const TOUCH_RECYCLED: Region = Region::after(TOUCH_EVENTS, 1);
pub const TOUCH_DESCRIPTORS: Region = Region::after(TOUCH_RECYCLED, 1);
pub const DISK_REQUESTS: Region = Region::after(TOUCH_DESCRIPTORS, 1);
pub const DISK_RESULTS: Region = Region::after(DISK_REQUESTS, 1);
pub const DISK_DESCRIPTORS: Region = Region::after(DISK_RESULTS, 1);
pub const DISK_DATA: Region = Region::after(DISK_DESCRIPTORS, disk_layout::SLOTS as u64);
pub const NET_REQUESTS: Region = Region::after(DISK_DATA, 1);
pub const NET_RESULTS: Region = Region::after(NET_REQUESTS, 1);
pub const NET_DESCRIPTORS: Region = Region::after(NET_RESULTS, 1);
pub const NET_RECEIVED: Region = Region::after(NET_DESCRIPTORS, net_layout::BUFFER_PAGES as u64);
pub const NET_TO_SEND: Region = Region::after(NET_RECEIVED, net_layout::BUFFER_PAGES as u64);
pub const SOUND_REQUESTS: Region = Region::after(NET_TO_SEND, 1);
pub const SOUND_RESULTS: Region = Region::after(SOUND_REQUESTS, 1);
pub const SOUND_DESCRIPTORS: Region = Region::after(SOUND_RESULTS, 1);
pub const SOUND_SAMPLES: Region =
    Region::after(SOUND_DESCRIPTORS, sound_layout::SAMPLE_PAGES as u64);
const REGIONS_OF_SERVICES: [Region; 18] = [
    DRAWING,
    SCREEN_PIXELS,
    TOUCH_EVENTS,
    TOUCH_RECYCLED,
    TOUCH_DESCRIPTORS,
    DISK_REQUESTS,
    DISK_RESULTS,
    DISK_DESCRIPTORS,
    DISK_DATA,
    NET_REQUESTS,
    NET_RESULTS,
    NET_DESCRIPTORS,
    NET_RECEIVED,
    NET_TO_SEND,
    SOUND_REQUESTS,
    SOUND_RESULTS,
    SOUND_DESCRIPTORS,
    SOUND_SAMPLES,
];
const SHARED_BY_SERVICES: usize = REGIONS_OF_SERVICES.len();

const fn with_regions_of_services<const OWN: usize, const ALL: usize>(
    own: [Region; OWN],
) -> [Region; ALL] {
    assert!(ALL == SHARED_BY_SERVICES + OWN);
    let mut regions = [DRAWING; ALL];
    let mut number = 0;
    while number < ALL {
        regions[number] = if number < SHARED_BY_SERVICES {
            REGIONS_OF_SERVICES[number]
        } else {
            own[number - SHARED_BY_SERVICES]
        };
        number += 1;
    }
    regions
}

pub const SPEAKER_ENDPOINT: EndpointId = endpoint_of(SPEAKER_PROCESS);
pub const NETWORK_ENDPOINT: EndpointId = endpoint_of(NETWORK_PROCESS);
pub const DISK_ENDPOINT: EndpointId = endpoint_of(DISK_PROCESS);
pub const BUTTON_ENDPOINT: EndpointId = endpoint_of(BUTTON_PROCESS);
pub const TOUCH_ENDPOINT: EndpointId = endpoint_of(TOUCH_PROCESS);
const TOUCH_EVENTS_ADDRESS: u64 = 0x6300_0000;
const TOUCH_RECYCLED_ADDRESS: u64 = 0x6300_1000;
const SCREEN_PAGES: u64 = screen::BYTES.div_ceil(PAGE_SIZE);
const DISK_REQUESTS_ADDRESS: u64 = 0x6400_0000;
const DISK_RESULTS_ADDRESS: u64 = 0x6400_1000;
const NET_REQUESTS_ADDRESS: u64 = 0x6C00_0000;
const NET_RESULTS_ADDRESS: u64 = 0x6C00_1000;
const SOUND_REQUESTS_ADDRESS: u64 = 0x6480_0000;
const SOUND_RESULTS_ADDRESS: u64 = 0x6480_1000;
const SOUND_SAMPLES_ADDRESS: u64 = 0x6490_0000;
#[cfg(any(
    feature = "app",
    not(any(
        feature = "storage",
        feature = "storm",
        feature = "internet",
        feature = "encryption"
    ))
))]
const DELIVERY_ADDRESS: u64 = 0x6030_0000;
const DRAWING_ADDRESS: u64 = 0x6100_0000;
const SCREEN_PIXELS_ADDRESS: u64 = 0x6200_0000;

#[cfg(any(
    feature = "app",
    not(any(
        feature = "storage",
        feature = "storm",
        feature = "internet",
        feature = "encryption"
    ))
))]
const DRAWING_TO_WRITE: View = View {
    address: DRAWING_ADDRESS,
    region: DRAWING,
    access: ViewAccess::ReadWrite,
    is_cleared_on_start: false,
};
#[cfg(any(
    feature = "app",
    not(any(
        feature = "storage",
        feature = "storm",
        feature = "internet",
        feature = "encryption"
    ))
))]
const fn delivery_in(region: Region) -> View {
    View {
        address: DELIVERY_ADDRESS,
        region,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: false,
    }
}
static VIEWS_OF_DISPLAY: [View; 2] = [
    View {
        address: DRAWING_ADDRESS,
        region: DRAWING,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: false,
    },
    View {
        address: SCREEN_PIXELS_ADDRESS,
        region: SCREEN_PIXELS,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static VIEWS_OF_DISK: [View; 2] = [
    View {
        address: DISK_REQUESTS_ADDRESS,
        region: DISK_REQUESTS,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: DISK_RESULTS_ADDRESS,
        region: DISK_RESULTS,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: false,
    },
];
static VIEWS_OF_NETWORK: [View; 2] = [
    View {
        address: NET_REQUESTS_ADDRESS,
        region: NET_REQUESTS,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: NET_RESULTS_ADDRESS,
        region: NET_RESULTS,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: false,
    },
];
static VIEWS_OF_SPEAKER: [View; 3] = [
    View {
        address: SOUND_REQUESTS_ADDRESS,
        region: SOUND_REQUESTS,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: SOUND_RESULTS_ADDRESS,
        region: SOUND_RESULTS,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: false,
    },
    View {
        address: SOUND_SAMPLES_ADDRESS,
        region: SOUND_SAMPLES,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static VIEWS_OF_TOUCH: [View; 2] = [
    View {
        address: TOUCH_EVENTS_ADDRESS,
        region: TOUCH_EVENTS,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: false,
    },
    View {
        address: TOUCH_RECYCLED_ADDRESS,
        region: TOUCH_RECYCLED,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static RIGHTS_OF_TOUCH: [Capability; 2] = [receive_at(TOUCH_PROCESS), send_to(OWNER_PROCESS)];
static RIGHTS_OF_BUTTON: [Capability; 2] = [receive_at(BUTTON_PROCESS), send_to(OWNER_PROCESS)];
static RIGHTS_OF_CONSOLE: [Capability; 1] = [receive_at(CONSOLE_PROCESS)];
static RIGHTS_OF_DISK: [Capability; 1] = [receive_at(DISK_PROCESS)];
static RIGHTS_OF_NETWORK: [Capability; 1] = [receive_at(NETWORK_PROCESS)];
static RIGHTS_OF_SPEAKER: [Capability; 1] = [receive_at(SPEAKER_PROCESS)];
static RIGHTS_OF_DISPLAY: [Capability; 1] = [receive_at(DISPLAY_PROCESS)];

#[derive(Clone, Copy)]
pub enum Driven {
    Disk,
    Network,
    Speaker,
    Touch,
}

pub struct Entry {
    pub name: &'static str,
    pub program: &'static Program,
    pub argument: u64,
    pub urgency: Urgency,
    pub pace: Pace,
    pub guaranteed: u16,
    pub quota: u16,
    pub stack_pages: usize,
    pub device: Option<DeviceWindow>,
    pub views: &'static [View],
    pub granted: &'static [Capability],
    pub drives: Option<Driven>,
    pub marks_system: bool,
    pub replaces_other_system: bool,
    pub starts_stopped: bool,
    pub reports_to: Option<EndpointId>,
}

const fn console() -> Entry {
    Entry {
        device: Some(DeviceWindow {
            address: CONSOLE_DEVICE_ADDRESS,
            device: board::SERIAL_PORT,
        }),
        ..service("console", &CONSOLE, &RIGHTS_OF_CONSOLE)
    }
}

const fn button() -> Entry {
    Entry {
        device: Some(DeviceWindow {
            address: BUTTON_DEVICE_ADDRESS,
            device: board::BUTTONS,
        }),
        ..service("button", &BUTTON_DRIVER, &RIGHTS_OF_BUTTON)
    }
}

const fn display() -> Entry {
    Entry {
        views: &VIEWS_OF_DISPLAY,
        ..service("display", &DISPLAY, &RIGHTS_OF_DISPLAY)
    }
}

const fn disk() -> Entry {
    Entry {
        views: &VIEWS_OF_DISK,
        drives: Some(Driven::Disk),
        ..service("disk", &DISK_DRIVER, &RIGHTS_OF_DISK)
    }
}

const fn network() -> Entry {
    Entry {
        views: &VIEWS_OF_NETWORK,
        drives: Some(Driven::Network),
        ..service("network", &NETWORK_DRIVER, &RIGHTS_OF_NETWORK)
    }
}

const fn speaker() -> Entry {
    Entry {
        views: &VIEWS_OF_SPEAKER,
        drives: Some(Driven::Speaker),
        ..service("speaker", &SPEAKER, &RIGHTS_OF_SPEAKER)
    }
}

const fn touch() -> Entry {
    Entry {
        views: &VIEWS_OF_TOUCH,
        drives: Some(Driven::Touch),
        ..service("touch", &TOUCH_DRIVER, &RIGHTS_OF_TOUCH)
    }
}

const fn service(
    name: &'static str,
    program: &'static Program,
    granted: &'static [Capability],
) -> Entry {
    Entry {
        name,
        program,
        argument: 0,
        urgency: URGENCY_OF_SERVICES,
        pace: Pace::Quiet,
        guaranteed: SMALL_QUOTA,
        quota: SMALL_QUOTA,
        stack_pages: SMALL_STACK_PAGES,
        device: None,
        views: &[],
        granted,
        drives: None,
        marks_system: false,
        replaces_other_system: false,
        starts_stopped: false,
        reports_to: None,
    }
}

const fn receive_at(process: usize) -> Capability {
    Capability::Receive {
        endpoint: endpoint_of(process),
    }
}

const fn endpoint_of(process: usize) -> EndpointId {
    EndpointId::from_index(process)
}

const fn print_as(process: usize) -> Capability {
    Capability::Send {
        endpoint: endpoint_of(CONSOLE_PROCESS),
        badge: Badge(process as u64),
    }
}

const fn send_to(process: usize) -> Capability {
    Capability::Send {
        endpoint: endpoint_of(process),
        badge: Badge(0),
    }
}
