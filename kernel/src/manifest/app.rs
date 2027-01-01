use super::{
    CONSOLE_PROCESS, DISK_DATA, DISK_DESCRIPTORS, DISK_REQUESTS, DISK_RESULTS, DISPLAY_PROCESS,
    DRAWING, DRAWING_TO_WRITE, Entry, Region, SCREEN_PIXELS, SERVICES, TOUCH_DESCRIPTORS,
    TOUCH_EVENTS, TOUCH_PROCESS, TOUCH_RECYCLED, URGENCY_OF_APPS, View, console, disk, display,
    receive_at, send_to, service, touch,
};
use crate::programs::APPBOX;
use choscormobile_kcore::capability::Capability;

pub const PROCESSES: usize = SERVICES + 1;

const APP_PROCESS: usize = SERVICES;
const APP_QUOTA: u16 = 4096;
const APP_STACK_PAGES: usize = 128;

pub static SHARED_REGIONS: [Region; 9] = [
    DRAWING,
    SCREEN_PIXELS,
    TOUCH_EVENTS,
    TOUCH_RECYCLED,
    TOUCH_DESCRIPTORS,
    DISK_REQUESTS,
    DISK_RESULTS,
    DISK_DESCRIPTORS,
    DISK_DATA,
];

static VIEWS_OF_APP: [View; 1] = [DRAWING_TO_WRITE];
static RIGHTS_OF_APP: [Capability; 4] = [
    send_to(CONSOLE_PROCESS),
    send_to(DISPLAY_PROCESS),
    send_to(TOUCH_PROCESS),
    receive_at(APP_PROCESS),
];

pub static MANIFEST: [Entry; PROCESSES] = [
    console(),
    display(),
    touch(),
    disk(),
    Entry {
        urgency: URGENCY_OF_APPS,
        quota: APP_QUOTA,
        stack_pages: APP_STACK_PAGES,
        views: &VIEWS_OF_APP,
        ..service("app", &APPBOX, &RIGHTS_OF_APP)
    },
];
