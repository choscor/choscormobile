use super::{
    Entry, NET_RECEIVED, NET_TO_SEND, NETWORK_PROCESS, Region, SERVICES, SHARED_BY_SERVICES,
    SOUND_SAMPLES, View, ViewAccess, button, console, disk, display, endpoint_of, network,
    print_as, receive_at, send_to, service, speaker, touch, with_regions_of_services,
};
use crate::programs::{NET_CHECKS, NETBOX};
use choscormobile_kcore::capability::{Badge, Capability, ProcessId};

pub const PROCESSES: usize = SERVICES + 2;

const NETBOX_PROCESS: usize = SERVICES;
const CHECKS_PROCESS: usize = SERVICES + 1;
const NETBOX_QUOTA: u16 = 768;
const NETBOX_STACK_PAGES: usize = 32;
const CHECKS_QUOTA: u16 = 128;
const CHECKS_STACK_PAGES: usize = 32;
const NET_RECEIVED_ADDRESS: u64 = 0x6C10_0000;
const NET_TO_SEND_ADDRESS: u64 = 0x6C20_0000;
const LINES_ADDRESS: u64 = 0x6C30_0000;
const LINES_PAGES: u64 = 8;
const LINES: Region = Region::after(SOUND_SAMPLES, LINES_PAGES);
const BADGE_OF_CLIENT: Badge = Badge(1);

pub const DELIVERY: Option<Region> = None;

pub static SHARED_REGIONS: [Region; SHARED_BY_SERVICES + 1] = with_regions_of_services([LINES]);

const VIEW_OF_LINES: View = View {
    address: LINES_ADDRESS,
    region: LINES,
    access: ViewAccess::ReadWrite,
    is_cleared_on_start: false,
};
static VIEWS_OF_NETBOX: [View; 3] = [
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
    VIEW_OF_LINES,
];
static VIEWS_OF_CHECKS: [View; 1] = [VIEW_OF_LINES];
static RIGHTS_OF_DRIVER: [Capability; 2] = [receive_at(NETWORK_PROCESS), send_to(NETBOX_PROCESS)];
static RIGHTS_OF_NETBOX: [Capability; 3] = [
    receive_at(NETBOX_PROCESS),
    send_to(NETWORK_PROCESS),
    send_to(CHECKS_PROCESS),
];
static RIGHTS_OF_CHECKS: [Capability; 6] = [
    receive_at(CHECKS_PROCESS),
    print_as(CHECKS_PROCESS),
    Capability::PowerOff,
    Capability::Send {
        endpoint: endpoint_of(NETBOX_PROCESS),
        badge: BADGE_OF_CLIENT,
    },
    supervise(NETBOX_PROCESS),
    supervise(NETWORK_PROCESS),
];

const fn supervise(process: usize) -> Capability {
    Capability::Supervise {
        process: ProcessId::from_index(process),
    }
}

pub static MANIFEST: [Entry; PROCESSES] = [
    console(),
    display(),
    touch(),
    disk(),
    button(),
    speaker(),
    Entry {
        granted: &RIGHTS_OF_DRIVER,
        ..network()
    },
    Entry {
        guaranteed: NETBOX_QUOTA,
        quota: NETBOX_QUOTA,
        stack_pages: NETBOX_STACK_PAGES,
        views: &VIEWS_OF_NETBOX,
        ..service("netbox", &NETBOX, &RIGHTS_OF_NETBOX)
    },
    Entry {
        guaranteed: CHECKS_QUOTA,
        quota: CHECKS_QUOTA,
        stack_pages: CHECKS_STACK_PAGES,
        views: &VIEWS_OF_CHECKS,
        ..service("checks", &NET_CHECKS, &RIGHTS_OF_CHECKS)
    },
];
