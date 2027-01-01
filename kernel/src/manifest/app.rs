use super::{
    BUTTON_PROCESS, CONSOLE_PROCESS, DISK_DATA, DISK_DESCRIPTORS, DISK_PROCESS, DISK_REQUESTS,
    DISK_RESULTS, DISPLAY_PROCESS, DRAWING, DRAWING_TO_WRITE, Entry, OWNER_PROCESS, Region,
    SCREEN_PAGES, SCREEN_PIXELS, SERVICES, TOUCH_DESCRIPTORS, TOUCH_EVENTS, TOUCH_PROCESS,
    TOUCH_RECYCLED, URGENCY_OF_APPS, View, ViewAccess, button, console, delivery_in, disk, display,
    endpoint_of, receive_at, send_to, service, touch,
};
use crate::programs::{APPBOX, HOARDER, INTRUDER, KEEPER, Program, SHELL_SERVICE, STOREBOX};
use choscormobile_kcore::capability::{Badge, Capability, ProcessId};
use choscormobile_kcore::paging::PAGE_SIZE;
use choscormobile_kcore::system::Urgency;

pub const PROCESSES: usize = SERVICES + 2 + SURFACES + 1;

const SURFACES: usize = 7;
const APPS: u64 = SURFACES as u64 - 1;
const KEEPER_QUOTA: u16 = 768;
const KEEPER_STACK_PAGES: usize = 32;
const SHELL_PROCESS: usize = OWNER_PROCESS;
const HOME_QUOTA: u16 = 3500;
const GUARANTEED_TO_AN_APP: u16 = 2048;
const APP_QUOTA: u16 = 16_384;
const APP_STACK_PAGES: usize = 128;
const URGENCY_OF_SHELL: Urgency = Urgency(1);
const SHELL_QUOTA: u16 = 128;
const SHELL_STACK_PAGES: usize = 32;
const SHELL_RIGHTS: usize = 6 + 2 * SURFACES;
const STORE_PROCESS: usize = SERVICES;
const KEEPER_PROCESS: usize = SERVICES + 1;
const STORE_QUOTA: u16 = 6500;
const STORE_STACK_PAGES: usize = 16;
const DISK_DATA_ADDRESS: u64 = 0x6410_0000;
const WINDOW_ADDRESS: u64 = 0x6500_0000;
const WINDOWS_ADDRESS_IN_STORE: u64 = 0x6600_0000;
const PAGES_PER_WINDOW: u64 = 16;
const WINDOW_OF_KEEPER: usize = SURFACES - 1;
const MANAGER_OF_STORE: Badge = Badge(1 << 63 | (WINDOW_OF_KEEPER as u64) << 32);
const WINDOWS: Region = Region::after(DISK_DATA, SURFACES as u64 * PAGES_PER_WINDOW);
const LIST_PAGES: u64 = 5;
const PACKAGE_PAGES: u64 = 1 + (1 << 20) / PAGE_SIZE;
const PACKAGES: Region = Region::after(DELIVERY_REGION, LIST_PAGES + APPS * PACKAGE_PAGES);
const PACKAGE_ADDRESS: u64 = 0x6900_0000;
const PACKAGES_ADDRESS: u64 = 0x6A00_0000;
const FIXED_REGIONS: usize = 12;
const DELIVERY_REGION: Region = Region::after(WINDOWS, 1 + MOST_DELIVERED_PAGES);
const MOST_DELIVERED_PAGES: u64 = 256;
const APP_PROGRAM: &Program = if cfg!(feature = "intruder") {
    &INTRUDER
} else if cfg!(feature = "hoarder") {
    &HOARDER
} else {
    &APPBOX
};
const SURFACE_ADDRESS: u64 = 0x6700_0000;
const SURFACES_TO_READ_ADDRESS: u64 = 0x6800_0000;

pub const DELIVERY: Option<Region> = Some(DELIVERY_REGION);

pub static SHARED_REGIONS: [Region; FIXED_REGIONS + SURFACES] = every_region();

static VIEWS_OF_STORE: [View; 2] = [
    View {
        address: DISK_DATA_ADDRESS,
        region: DISK_DATA,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
    View {
        address: WINDOWS_ADDRESS_IN_STORE,
        region: WINDOWS,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static RIGHTS_OF_STORE: [Capability; 3] = [
    receive_at(STORE_PROCESS),
    send_to(DISK_PROCESS),
    supervise(DISK_PROCESS),
];
static VIEWS_OF_KEEPER: [View; 3] = [
    window_of(WINDOW_OF_KEEPER),
    delivery_in(DELIVERY_REGION),
    View {
        address: PACKAGES_ADDRESS,
        region: PACKAGES,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];
static RIGHTS_OF_KEEPER: [Capability; 5] = [
    receive_at(KEEPER_PROCESS),
    Capability::Send {
        endpoint: endpoint_of(SHELL_PROCESS),
        badge: Badge(SURFACES as u64),
    },
    Capability::Send {
        endpoint: endpoint_of(STORE_PROCESS),
        badge: MANAGER_OF_STORE,
    },
    supervise(STORE_PROCESS),
    send_to(CONSOLE_PROCESS),
];
static VIEWS_OF_HOME: [View; 2] = [surface_to_draw(0), package_of(0)];
static VIEWS_OF_APPS: [[View; 3]; SURFACES] = every_view_of_an_app();
static RIGHTS_OF_HOME: [Capability; 3] = rights_of_surface(0);
static RIGHTS_OF_APPS: [[Capability; 4]; SURFACES] = every_right_of_an_app();
static VIEWS_OF_SHELL: [View; SURFACES + 1] = every_view_of_the_shell();
static RIGHTS_OF_SHELL: [Capability; SHELL_RIGHTS] = every_right_of_the_shell();

pub static MANIFEST: [Entry; PROCESSES] = every_entry();

const fn region_of(surface: usize) -> Region {
    let mut region = Region::after(PACKAGES, SCREEN_PAGES);
    let mut before = 0;
    while before < surface {
        region = Region::after(region, SCREEN_PAGES);
        before += 1;
    }
    region
}

const fn process_of(surface: usize) -> usize {
    KEEPER_PROCESS + 1 + surface
}

pub const fn is_app(process: usize) -> bool {
    process_of(0) <= process && process < process_of(SURFACES)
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
    regions[9] = WINDOWS;
    regions[10] = DELIVERY_REGION;
    regions[11] = PACKAGES;
    let mut surface = 0;
    while surface < SURFACES {
        regions[FIXED_REGIONS + surface] = region_of(surface);
        surface += 1;
    }
    regions
}

const fn supervise(process: usize) -> Capability {
    Capability::Supervise {
        process: ProcessId::from_index(process),
    }
}

const fn window_of(number: usize) -> View {
    View {
        address: WINDOW_ADDRESS,
        region: WINDOWS.part(number as u64 * PAGES_PER_WINDOW, PAGES_PER_WINDOW),
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: true,
    }
}

const fn package_of(surface: usize) -> View {
    let region = match (surface as u64).checked_sub(1) {
        None => PACKAGES.part(0, LIST_PAGES),
        Some(app) => PACKAGES.part(LIST_PAGES + app * PACKAGE_PAGES, PACKAGE_PAGES),
    };
    View {
        address: PACKAGE_ADDRESS,
        region,
        access: ViewAccess::ReadOnly,
        is_cleared_on_start: true,
    }
}

const fn surface_to_draw(surface: usize) -> View {
    View {
        address: SURFACE_ADDRESS,
        region: region_of(surface),
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: true,
    }
}

const fn every_view_of_an_app() -> [[View; 3]; SURFACES] {
    let mut views = [const { [DRAWING_TO_WRITE, DRAWING_TO_WRITE, DRAWING_TO_WRITE] }; SURFACES];
    let mut surface = 0;
    while surface < SURFACES {
        let window = if surface == 0 { 0 } else { surface - 1 };
        views[surface] = [
            surface_to_draw(surface),
            window_of(window),
            package_of(surface),
        ];
        surface += 1;
    }
    views
}

const fn rights_of_surface(surface: usize) -> [Capability; 3] {
    [
        send_to(CONSOLE_PROCESS),
        Capability::Send {
            endpoint: endpoint_of(SHELL_PROCESS),
            badge: Badge(surface as u64),
        },
        receive_at(process_of(surface)),
    ]
}

const fn every_right_of_an_app() -> [[Capability; 4]; SURFACES] {
    let mut rights = [[Capability::Empty; 4]; SURFACES];
    let mut surface = 0;
    while surface < SURFACES {
        let [console, shell, own] = rights_of_surface(surface);
        let keeper = Capability::Send {
            endpoint: endpoint_of(KEEPER_PROCESS),
            badge: Badge(surface as u64),
        };
        rights[surface] = [console, shell, own, keeper];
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
        rights[3 + SURFACES + surface] = supervise(process_of(surface));
        surface += 1;
    }
    rights[3 + 2 * SURFACES] = send_to(KEEPER_PROCESS);
    rights[4 + 2 * SURFACES] = supervise(KEEPER_PROCESS);
    rights[5 + 2 * SURFACES] = send_to(BUTTON_PROCESS);
    rights
}

const fn every_entry() -> [Entry; PROCESSES] {
    let mut entries = [const { console() }; PROCESSES];
    entries[DISPLAY_PROCESS] = display();
    entries[TOUCH_PROCESS] = touch();
    entries[BUTTON_PROCESS] = button();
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
            guaranteed: if is_home {
                HOME_QUOTA
            } else {
                GUARANTEED_TO_AN_APP
            },
            quota: if is_home { HOME_QUOTA } else { APP_QUOTA },
            stack_pages: APP_STACK_PAGES,
            views: if is_home {
                &VIEWS_OF_HOME
            } else {
                &VIEWS_OF_APPS[surface]
            },
            starts_stopped: !is_home,
            reports_to: Some(endpoint_of(SHELL_PROCESS)),
            ..service(
                if is_home { "home" } else { "app" },
                if is_home { &APPBOX } else { APP_PROGRAM },
                if is_home {
                    &RIGHTS_OF_HOME
                } else {
                    &RIGHTS_OF_APPS[surface]
                },
            )
        };
        surface += 1;
    }
    entries[STORE_PROCESS] = Entry {
        urgency: URGENCY_OF_SHELL,
        argument: SURFACES as u64,
        guaranteed: STORE_QUOTA,
        quota: STORE_QUOTA,
        stack_pages: STORE_STACK_PAGES,
        views: &VIEWS_OF_STORE,
        ..service("store", &STOREBOX, &RIGHTS_OF_STORE)
    };
    entries[KEEPER_PROCESS] = Entry {
        urgency: URGENCY_OF_SHELL,
        guaranteed: KEEPER_QUOTA,
        quota: KEEPER_QUOTA,
        stack_pages: KEEPER_STACK_PAGES,
        views: &VIEWS_OF_KEEPER,
        reports_to: Some(endpoint_of(SHELL_PROCESS)),
        ..service("keeper", &KEEPER, &RIGHTS_OF_KEEPER)
    };
    entries[SHELL_PROCESS] = Entry {
        urgency: URGENCY_OF_SHELL,
        guaranteed: SHELL_QUOTA,
        quota: SHELL_QUOTA,
        stack_pages: SHELL_STACK_PAGES,
        views: &VIEWS_OF_SHELL,
        ..service("shell", &SHELL_SERVICE, &RIGHTS_OF_SHELL)
    };
    entries
}
