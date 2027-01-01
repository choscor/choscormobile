use super::{
    CONSOLE_PROCESS, DISK_DATA, DISK_DESCRIPTORS, DISK_PROCESS, DISK_REQUESTS, DISK_RESULTS,
    DRAWING, Entry, Region, SCREEN_PIXELS, SERVICES, TOUCH_DESCRIPTORS, TOUCH_EVENTS,
    TOUCH_RECYCLED, View, ViewAccess, button, console, disk, display, endpoint_of, receive_at,
    send_to, service, touch,
};
use crate::programs::{STORE_CHECKS, STOREBOX};
use choscormobile_kcore::capability::{Badge, Capability, ProcessId};

pub const PROCESSES: usize = SERVICES + 2;

const STORE_PROCESS: usize = SERVICES;
const STORE_QUOTA: u16 = 6500;
const STORE_STACK_PAGES: usize = 16;
const CHECKS_QUOTA: u16 = 128;
const CHECKS_STACK_PAGES: usize = 16;
const DISK_DATA_ADDRESS: u64 = 0x6410_0000;
const WINDOWS: u64 = 2;
const PAGES_PER_WINDOW: u64 = 16;
const WINDOWS_ADDRESS_IN_STORE: u64 = 0x6600_0000;
const WINDOWS_ADDRESS_IN_CHECKS: u64 = 0x6500_0000;
const WINDOWS_REGION: Region = Region::after(DISK_DATA, WINDOWS * PAGES_PER_WINDOW);
const MANAGER_OF_STORE: Badge = Badge(1 << 63 | 1);

pub const DELIVERY: Option<Region> = None;

pub static SHARED_REGIONS: [Region; 10] = [
    DRAWING,
    SCREEN_PIXELS,
    TOUCH_EVENTS,
    TOUCH_RECYCLED,
    TOUCH_DESCRIPTORS,
    DISK_REQUESTS,
    DISK_RESULTS,
    DISK_DESCRIPTORS,
    DISK_DATA,
    WINDOWS_REGION,
];

static VIEWS_OF_STORE: [View; 2] = [
    View {
        address: DISK_DATA_ADDRESS,
        region: DISK_DATA,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: WINDOWS_ADDRESS_IN_STORE,
        region: WINDOWS_REGION,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static VIEWS_OF_CHECKS: [View; 1] = [View {
    address: WINDOWS_ADDRESS_IN_CHECKS,
    region: WINDOWS_REGION,
    access: ViewAccess::ReadWrite,
    is_cleared_on_start: false,
}];
static RIGHTS_OF_STORE: [Capability; 3] = [
    receive_at(STORE_PROCESS),
    send_to(DISK_PROCESS),
    SUPERVISE_DISK,
];
static RIGHTS_OF_CHECKS: [Capability; 4] = [
    send_to(CONSOLE_PROCESS),
    Capability::PowerOff,
    Capability::Send {
        endpoint: endpoint_of(STORE_PROCESS),
        badge: MANAGER_OF_STORE,
    },
    SUPERVISE_DISK,
];
const SUPERVISE_DISK: Capability = Capability::Supervise {
    process: ProcessId::from_index(DISK_PROCESS),
};

pub static MANIFEST: [Entry; PROCESSES] = [
    console(),
    display(),
    touch(),
    disk(),
    button(),
    Entry {
        argument: WINDOWS,
        guaranteed: STORE_QUOTA,
        quota: STORE_QUOTA,
        stack_pages: STORE_STACK_PAGES,
        views: &VIEWS_OF_STORE,
        ..service("store", &STOREBOX, &RIGHTS_OF_STORE)
    },
    Entry {
        guaranteed: CHECKS_QUOTA,
        quota: CHECKS_QUOTA,
        stack_pages: CHECKS_STACK_PAGES,
        views: &VIEWS_OF_CHECKS,
        ..service("checks", &STORE_CHECKS, &RIGHTS_OF_CHECKS)
    },
];
