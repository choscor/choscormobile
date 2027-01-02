use super::netbox::{LINES, call_netbox, netbox, supervise};
use super::tlsbox::{
    MANAGER_OF_INTERNET, PLACES_OF_INTERNET, WINDOW_OF_INTERNET, call_tlsbox, tlsbox,
};
use super::{
    Entry, NETWORK_PROCESS, Region, SERVICES, SHARED_BY_SERVICES, View, ViewAccess, button,
    console, disk, display, network, print_as, receive_at, send_to, service, speaker, touch,
    with_regions_of_services,
};
use crate::programs::{TLS_CHECKS, TLSBOX_ON_TRIAL};
use choscormobile_kcore::capability::{Badge, Capability};

pub const PROCESSES: usize = SERVICES + 3;

const NETBOX_PROCESS: usize = SERVICES;
const TLSBOX_PROCESS: usize = SERVICES + 1;
const CHECKS_PROCESS: usize = SERVICES + 2;
const WITH_CHECKS: u64 = 0;
const CHECKS_QUOTA: u16 = 128;
const CHECKS_STACK_PAGES: usize = 16;
pub const DELIVERY: Option<Region> = None;

pub static SHARED_REGIONS: [Region; SHARED_BY_SERVICES + 2] =
    with_regions_of_services([LINES, PLACES_OF_INTERNET]);

static VIEWS_OF_CHECKS: [View; 1] = [View {
    address: WINDOW_OF_INTERNET,
    region: PLACES_OF_INTERNET,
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
    call_tlsbox(TLSBOX_PROCESS, Badge(1)),
    call_tlsbox(TLSBOX_PROCESS, Badge(2)),
    call_tlsbox(TLSBOX_PROCESS, MANAGER_OF_INTERNET),
    supervise(NETBOX_PROCESS),
    supervise(TLSBOX_PROCESS),
];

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
    tlsbox(&TLSBOX_ON_TRIAL, WITH_CHECKS, &RIGHTS_OF_TLSBOX),
    Entry {
        guaranteed: CHECKS_QUOTA,
        quota: CHECKS_QUOTA,
        stack_pages: CHECKS_STACK_PAGES,
        views: &VIEWS_OF_CHECKS,
        ..service("checks", &TLS_CHECKS, &RIGHTS_OF_CHECKS)
    },
];
