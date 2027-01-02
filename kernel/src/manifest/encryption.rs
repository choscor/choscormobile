use super::netbox::{LINES, VIEW_OF_LINES, call_netbox, netbox, supervise};
use super::{
    Entry, NETWORK_PROCESS, Region, SERVICES, SHARED_BY_SERVICES, View, ViewAccess, button,
    console, disk, display, endpoint_of, network, print_as, receive_at, send_to, service, speaker,
    touch, with_regions_of_services,
};
use crate::programs::{TLS_CHECKS, TLSBOX_ON_TRIAL};
use choscormobile_kcore::capability::{Badge, Capability};

pub const PROCESSES: usize = SERVICES + 3;

const NETBOX_PROCESS: usize = SERVICES;
const TLSBOX_PROCESS: usize = SERVICES + 1;
const CHECKS_PROCESS: usize = SERVICES + 2;
const TLSBOX_QUOTA: u16 = 1536;
const TLSBOX_STACK_PAGES: usize = 32;
const CHECKS_QUOTA: u16 = 128;
const CHECKS_STACK_PAGES: usize = 16;
const WINDOW_OF_INTERNET: u64 = 0x6C40_0000;
const WINDOWS_OF_INTERNET: u64 = 0x6C50_0000;
const PLACES: u64 = 8;
const PAGES_OF_PLACE: u64 = 4;
const WINDOWS: Region = Region::after(LINES, PLACES * PAGES_OF_PLACE);
const MANAGER: Badge = Badge(1 << 32);

pub const DELIVERY: Option<Region> = None;

pub static SHARED_REGIONS: [Region; SHARED_BY_SERVICES + 2] =
    with_regions_of_services([LINES, WINDOWS]);

static VIEWS_OF_TLSBOX: [View; 2] = [
    VIEW_OF_LINES,
    View {
        address: WINDOWS_OF_INTERNET,
        region: WINDOWS,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static VIEWS_OF_CHECKS: [View; 1] = [View {
    address: WINDOW_OF_INTERNET,
    region: WINDOWS,
    access: ViewAccess::ReadWrite,
    is_cleared_on_start: false,
}];
static RIGHTS_OF_DRIVER: [Capability; 2] = [receive_at(NETWORK_PROCESS), send_to(NETBOX_PROCESS)];
static RIGHTS_OF_NETBOX: [Capability; 3] = [
    receive_at(NETBOX_PROCESS),
    send_to(NETWORK_PROCESS),
    send_to(TLSBOX_PROCESS),
];
static RIGHTS_OF_TLSBOX: [Capability; 4] = [
    receive_at(TLSBOX_PROCESS),
    call_netbox(NETBOX_PROCESS),
    send_to(CHECKS_PROCESS),
    send_to(CHECKS_PROCESS),
];
static RIGHTS_OF_CHECKS: [Capability; 8] = [
    receive_at(CHECKS_PROCESS),
    print_as(CHECKS_PROCESS),
    Capability::PowerOff,
    call_tlsbox(Badge(1)),
    call_tlsbox(Badge(2)),
    call_tlsbox(MANAGER),
    supervise(NETBOX_PROCESS),
    supervise(TLSBOX_PROCESS),
];

const fn call_tlsbox(badge: Badge) -> Capability {
    Capability::Send {
        endpoint: endpoint_of(TLSBOX_PROCESS),
        badge,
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
    netbox(&RIGHTS_OF_NETBOX),
    Entry {
        guaranteed: TLSBOX_QUOTA,
        quota: TLSBOX_QUOTA,
        stack_pages: TLSBOX_STACK_PAGES,
        views: &VIEWS_OF_TLSBOX,
        ..service("tlsbox", &TLSBOX_ON_TRIAL, &RIGHTS_OF_TLSBOX)
    },
    Entry {
        guaranteed: CHECKS_QUOTA,
        quota: CHECKS_QUOTA,
        stack_pages: CHECKS_STACK_PAGES,
        views: &VIEWS_OF_CHECKS,
        ..service("checks", &TLS_CHECKS, &RIGHTS_OF_CHECKS)
    },
];
