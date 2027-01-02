use super::netbox::{LINES, VIEW_OF_LINES, call_netbox, netbox, supervise};
use super::{
    Entry, NETWORK_PROCESS, Region, SERVICES, SHARED_BY_SERVICES, View, button, console, disk,
    display, network, print_as, receive_at, send_to, service, speaker, touch,
    with_regions_of_services,
};
use crate::programs::NET_CHECKS;
use choscormobile_kcore::capability::Capability;

pub const PROCESSES: usize = SERVICES + 2;

const NETBOX_PROCESS: usize = SERVICES;
const CHECKS_PROCESS: usize = SERVICES + 1;
const CHECKS_QUOTA: u16 = 128;
const CHECKS_STACK_PAGES: usize = 32;

pub const DELIVERY: Option<Region> = None;

pub static SHARED_REGIONS: [Region; SHARED_BY_SERVICES + 1] = with_regions_of_services([LINES]);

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
    call_netbox(NETBOX_PROCESS),
    supervise(NETBOX_PROCESS),
    supervise(NETWORK_PROCESS),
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
    Entry {
        guaranteed: CHECKS_QUOTA,
        quota: CHECKS_QUOTA,
        stack_pages: CHECKS_STACK_PAGES,
        views: &VIEWS_OF_CHECKS,
        ..service("checks", &NET_CHECKS, &RIGHTS_OF_CHECKS)
    },
];
