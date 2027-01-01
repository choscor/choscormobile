use super::{
    CONSOLE_PROCESS, DISK_DATA, DISK_DESCRIPTORS, DISK_PROCESS, DISK_REQUESTS, DISK_RESULTS,
    DISPLAY_PROCESS, DRAWING, DRAWING_TO_WRITE, Entry, OWNER_PROCESS, Region, SCREEN_PAGES,
    SCREEN_PIXELS, SERVICES, TOUCH_DESCRIPTORS, TOUCH_EVENTS, TOUCH_PROCESS, TOUCH_RECYCLED,
    URGENCY_OF_APPS, View, ViewAccess, console, disk, display, endpoint_of, receive_at, send_to,
    service, touch,
};
use crate::programs::{APPBOX, INTRUDER, Program, SHELL_SERVICE};
use choscormobile_kcore::capability::{Badge, Capability, ProcessId};
use choscormobile_kcore::paging::PAGE_SIZE;
use choscormobile_kcore::system::Urgency;

pub const PROCESSES: usize = SERVICES + SURFACES + 1;

const SURFACES: usize = 7;
const SHELL_PROCESS: usize = OWNER_PROCESS;
const APP_QUOTA: u16 = 2200;
const APP_STACK_PAGES: usize = 128;
const URGENCY_OF_SHELL: Urgency = Urgency(1);
const SHELL_QUOTA: u16 = 128;
const SHELL_STACK_PAGES: usize = 32;
const SHELL_RIGHTS: usize = 3 + 2 * SURFACES;
const FIXED_REGIONS: usize = 9;
const APP_PROGRAM: &Program = if cfg!(feature = "intruder") {
    &INTRUDER
} else {
    &APPBOX
};
const SURFACE_ADDRESS: u64 = 0x6700_0000;
const SURFACES_TO_READ_ADDRESS: u64 = 0x6800_0000;

pub static SHARED_REGIONS: [Region; FIXED_REGIONS + SURFACES] = every_region();

static VIEWS_OF_APPS: [[View; 1]; SURFACES] = every_view_of_an_app();
static RIGHTS_OF_APPS: [[Capability; 3]; SURFACES] = every_right_of_an_app();
static VIEWS_OF_SHELL: [View; SURFACES + 1] = every_view_of_the_shell();
static RIGHTS_OF_SHELL: [Capability; SHELL_RIGHTS] = every_right_of_the_shell();

pub static MANIFEST: [Entry; PROCESSES] = every_entry();

const fn region_of(surface: usize) -> Region {
    let mut region = Region::after(DISK_DATA, SCREEN_PAGES);
    let mut before = 0;
    while before < surface {
        region = Region::after(region, SCREEN_PAGES);
        before += 1;
    }
    region
}

const fn process_of(surface: usize) -> usize {
    SERVICES + surface
}

const fn every_region() -> [Region; FIXED_REGIONS + SURFACES] {
    let mut regions = [DRAWING; FIXED_REGIONS + SURFACES];
    regions[1] = SCREEN_PIXELS;
    regions[2] = TOUCH_EVENTS;
    regions[3] = TOUCH_RECYCLED;
    regions[4] = TOUCH_DESCRIPTORS;
    regions[5] = DISK_REQUESTS;
    regions[6] = DISK_RESULTS;
    regions[7] = DISK_DESCRIPTORS;
    regions[8] = DISK_DATA;
    let mut surface = 0;
    while surface < SURFACES {
        regions[FIXED_REGIONS + surface] = region_of(surface);
        surface += 1;
    }
    regions
}

const fn every_view_of_an_app() -> [[View; 1]; SURFACES] {
    let mut views = [const { [DRAWING_TO_WRITE] }; SURFACES];
    let mut surface = 0;
    while surface < SURFACES {
        views[surface] = [View {
            address: SURFACE_ADDRESS,
            region: region_of(surface),
            access: ViewAccess::ReadWrite,
            is_cleared_on_start: true,
        }];
        surface += 1;
    }
    views
}

const fn every_right_of_an_app() -> [[Capability; 3]; SURFACES] {
    let mut rights = [[Capability::Empty; 3]; SURFACES];
    let mut surface = 0;
    while surface < SURFACES {
        rights[surface] = [
            send_to(CONSOLE_PROCESS),
            Capability::Send {
                endpoint: endpoint_of(SHELL_PROCESS),
                badge: Badge(surface as u64),
            },
            receive_at(process_of(surface)),
        ];
        surface += 1;
    }
    rights
}

const fn every_view_of_the_shell() -> [View; SURFACES + 1] {
    let mut views = [DRAWING_TO_WRITE; SURFACES + 1];
    let mut surface = 0;
    while surface < SURFACES {
        views[surface] = View {
            address: SURFACES_TO_READ_ADDRESS + surface as u64 * SCREEN_PAGES * PAGE_SIZE,
            region: region_of(surface),
            access: ViewAccess::ReadOnly,
            is_cleared_on_start: false,
        };
        surface += 1;
    }
    views
}

const fn every_right_of_the_shell() -> [Capability; SHELL_RIGHTS] {
    let mut rights = [Capability::Empty; SHELL_RIGHTS];
    rights[0] = receive_at(SHELL_PROCESS);
    rights[1] = send_to(DISPLAY_PROCESS);
    rights[2] = send_to(TOUCH_PROCESS);
    let mut surface = 0;
    while surface < SURFACES {
        rights[3 + surface] = send_to(process_of(surface));
        rights[3 + SURFACES + surface] = Capability::Supervise {
            process: ProcessId::from_index(process_of(surface)),
        };
        surface += 1;
    }
    rights
}

const fn every_entry() -> [Entry; PROCESSES] {
    let mut entries = [const { console() }; PROCESSES];
    entries[DISPLAY_PROCESS] = display();
    entries[TOUCH_PROCESS] = touch();
    entries[DISK_PROCESS] = disk();
    let mut surface = 0;
    while surface < SURFACES {
        let is_home = surface == 0;
        entries[process_of(surface)] = Entry {
            urgency: if is_home {
                URGENCY_OF_SHELL
            } else {
                URGENCY_OF_APPS
            },
            quota: APP_QUOTA,
            stack_pages: APP_STACK_PAGES,
            views: &VIEWS_OF_APPS[surface],
            starts_stopped: !is_home,
            reports_to: Some(endpoint_of(SHELL_PROCESS)),
            ..service(
                if is_home { "home" } else { "app" },
                if is_home { &APPBOX } else { APP_PROGRAM },
                &RIGHTS_OF_APPS[surface],
            )
        };
        surface += 1;
    }
    entries[SHELL_PROCESS] = Entry {
        urgency: URGENCY_OF_SHELL,
        quota: SHELL_QUOTA,
        stack_pages: SHELL_STACK_PAGES,
        views: &VIEWS_OF_SHELL,
        ..service("shell", &SHELL_SERVICE, &RIGHTS_OF_SHELL)
    };
    entries
}
