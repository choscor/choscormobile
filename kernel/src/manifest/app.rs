use super::netbox::{LINES, call_netbox, netbox, supervise};
use super::tlsbox::{
    MANAGER_OF_INTERNET, PAGES_OF_PLACE, PLACES_OF_INTERNET, WINDOW_OF_INTERNET, call_tlsbox,
    tlsbox,
};
use super::webbox::{PLACES_OF_PAGES, place_of_pages, webbox};
use super::{
    BUTTON_PROCESS, DISK_DATA, DISK_PROCESS, DISPLAY_PROCESS, DRAWING_TO_WRITE, Entry,
    NETWORK_PROCESS, OWNER_PROCESS, RUNNING_VERSION, Region, SCREEN_PAGES, SERVICES,
    SHARED_BY_SERVICES, SPEAKER_PROCESS, TOUCH_PROCESS, URGENCY_OF_APPS, View, ViewAccess, button,
    console, delivery_in, disk, display, endpoint_of, network, print_as, receive_at, send_to,
    service, speaker, touch, with_regions_of_services,
};
use crate::programs::{
    APPBOX, HOARDER, INSTALLER, INTRUDER, KEEPER, MODEMBOX, MUTINOUS_BUTTON, MUTINOUS_DISK,
    MUTINOUS_DISPLAY, MUTINOUS_TOUCH, Program, RAIDER, ROGUE, SHELL_SERVICE, STOREBOX, TEXTBOX,
    TURNCOAT, UPDATER,
};
use choscormobile_kcore::capability::{Badge, Capability};
use choscormobile_kcore::cores::Pace;
use choscormobile_kcore::paging::PAGE_SIZE;
use choscormobile_kcore::system::Urgency;

pub const PROCESSES: usize = SERVICES + 9 + SURFACES + 1;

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
const SHELL_RIGHTS: usize = 11 + 2 * SURFACES;
const STORE_PROCESS: usize = SERVICES;
const KEEPER_PROCESS: usize = SERVICES + 1;
const TEXTS_PROCESS: usize = SERVICES + 2;
const MODEM_PROCESS: usize = SERVICES + 3;
const NETBOX_PROCESS: usize = SERVICES + 4;
const TLSBOX_PROCESS: usize = SERVICES + 5;
const WEBBOX_PROCESS: usize = SERVICES + 6;
const UPDATER_PROCESS: usize = SERVICES + 7;
const INSTALLER_PROCESS: usize = SERVICES + 8;
const INSTALLER_QUOTA: u16 = 192;
const INSTALLER_STACK_PAGES: usize = 16;
const BADGE_OF_INSTALLER: Badge = Badge(SURFACES as u64 + 3);
const WINDOW_OF_INSTALLER: usize = SURFACES + 1;
const TEXTS_QUOTA: u16 = 160;
const TEXTS_STACK_PAGES: usize = 16;
const MODEM_ADDRESS: u64 = 0x6B00_0000;
const MODEM_PAGE: Region = Region::after(region_of(SURFACES - 1), 1);
const BADGE_OF_TEXTS: Badge = Badge(SURFACES as u64 + 1);
const BADGE_OF_TLSBOX: Badge = Badge(SURFACES as u64 + 2);
const RIGHTS_TO_ENCRYPT: usize = 11;
const BADGE_OF_MESSAGES: Badge = Badge(1);
const STORE_QUOTA: u16 = 6500;
const STORE_STACK_PAGES: usize = 16;
const DISK_DATA_ADDRESS: u64 = 0x6410_0000;
const WINDOW_ADDRESS: u64 = 0x6500_0000;
const WINDOWS_ADDRESS_IN_STORE: u64 = 0x6600_0000;
const PAGES_PER_WINDOW: u64 = 16;
const WINDOW_OF_KEEPER: usize = SURFACES - 1;
const WINDOW_OF_TEXTS: usize = SURFACES;
const WINDOW_COUNT: usize = SURFACES + 2;
const MANAGER_OF_STORE: Badge = Badge(1 << 63 | (WINDOW_OF_KEEPER as u64) << 32);
const WINDOWS: Region = Region::after(PLACES_OF_PAGES, WINDOW_COUNT as u64 * PAGES_PER_WINDOW);
const LIST_PAGES: u64 = 5 + 17 + 65 + 50;
const PACKAGE_PAGES: u64 = 1 + (1 << 20) / PAGE_SIZE;
const PACKAGES: Region = Region::after(DELIVERY_REGION, LIST_PAGES + APPS * PACKAGE_PAGES);
const PACKAGE_ADDRESS: u64 = 0x6900_0000;
const PACKAGES_ADDRESS: u64 = 0x6A00_0000;
const OWN_REGIONS: usize = 7 + SURFACES;
const DELIVERY_REGION: Region = Region::after(WINDOWS, 1 + MOST_DELIVERED_PAGES);
const MOST_DELIVERED_PAGES: u64 = 256;
const APP_PROGRAM: &Program = if cfg!(feature = "intruder") {
    &INTRUDER
} else if cfg!(feature = "raider") {
    &RAIDER
} else if cfg!(feature = "hoarder") {
    &HOARDER
} else {
    &APPBOX
};
#[cfg(not(feature = "online"))]
const ENCRYPTION_PROGRAM: &Program = &crate::programs::TLSBOX;
#[cfg(feature = "online")]
const ENCRYPTION_PROGRAM: &Program = &crate::programs::TLSBOX_ON_TRIAL;
const WITH_KEEPER: u64 = 1;
const TAKEN_OVER: &[(usize, &Program)] = if cfg!(feature = "turncoat") {
    &[
        (MODEM_PROCESS, &TURNCOAT),
        (TEXTS_PROCESS, &TURNCOAT),
        (NETBOX_PROCESS, &TURNCOAT),
        (TLSBOX_PROCESS, &TURNCOAT),
        (WEBBOX_PROCESS, &TURNCOAT),
    ]
} else if cfg!(feature = "rogue") {
    &[(NETWORK_PROCESS, &ROGUE), (SPEAKER_PROCESS, &ROGUE)]
} else if cfg!(feature = "mutiny") {
    &[
        (DISPLAY_PROCESS, &MUTINOUS_DISPLAY),
        (TOUCH_PROCESS, &MUTINOUS_TOUCH),
        (BUTTON_PROCESS, &MUTINOUS_BUTTON),
        (DISK_PROCESS, &MUTINOUS_DISK),
    ]
} else {
    &[]
};
const SURFACE_ADDRESS: u64 = 0x6700_0000;
const SURFACES_TO_READ_ADDRESS: u64 = 0x6800_0000;

pub const DELIVERY: Option<Region> = Some(DELIVERY_REGION);

pub static SHARED_REGIONS: [Region; SHARED_BY_SERVICES + OWN_REGIONS] =
    with_regions_of_services(own_regions());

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
static RIGHTS_OF_KEEPER: [Capability; 16] = [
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
    print_as(KEEPER_PROCESS),
    Capability::Send {
        endpoint: endpoint_of(TEXTS_PROCESS),
        badge: BADGE_OF_MESSAGES,
    },
    supervise(TEXTS_PROCESS),
    supervise(MODEM_PROCESS),
    supervise(NETBOX_PROCESS),
    supervise(TLSBOX_PROCESS),
    call_tlsbox(TLSBOX_PROCESS, MANAGER_OF_INTERNET),
    supervise(WEBBOX_PROCESS),
    supervise(NETWORK_PROCESS),
    supervise(UPDATER_PROCESS),
    supervise(INSTALLER_PROCESS),
    send_to(INSTALLER_PROCESS),
];
static VIEWS_OF_TEXTS: [View; 2] = [window_of(WINDOW_OF_TEXTS), MODEM_VIEW];
static VIEWS_OF_MODEM: [View; 1] = [MODEM_VIEW];
const MODEM_VIEW: View = View {
    address: MODEM_ADDRESS,
    region: MODEM_PAGE,
    access: ViewAccess::ReadWrite,
    is_cleared_on_start: false,
};
static RIGHTS_OF_TEXTS: [Capability; 5] = [
    receive_at(TEXTS_PROCESS),
    send_to(MODEM_PROCESS),
    Capability::Send {
        endpoint: endpoint_of(KEEPER_PROCESS),
        badge: BADGE_OF_TEXTS,
    },
    Capability::Send {
        endpoint: endpoint_of(SHELL_PROCESS),
        badge: BADGE_OF_TEXTS,
    },
    print_as(TEXTS_PROCESS),
];
static RIGHTS_OF_MODEM: [Capability; 2] = [receive_at(MODEM_PROCESS), send_to(TEXTS_PROCESS)];
static RIGHTS_OF_DRIVER: [Capability; 2] = [receive_at(NETWORK_PROCESS), send_to(NETBOX_PROCESS)];
static RIGHTS_OF_NETBOX: [Capability; 3] = [
    receive_at(NETBOX_PROCESS),
    send_to(NETWORK_PROCESS),
    send_to(TLSBOX_PROCESS),
];
static RIGHTS_OF_UPDATER: [Capability; 2] =
    [receive_at(UPDATER_PROCESS), print_as(UPDATER_PROCESS)];
static VIEWS_OF_INSTALLER: [View; 1] = [window_of(WINDOW_OF_INSTALLER)];
static RIGHTS_OF_INSTALLER: [Capability; 3] = [
    receive_at(INSTALLER_PROCESS),
    print_as(INSTALLER_PROCESS),
    Capability::Send {
        endpoint: endpoint_of(KEEPER_PROCESS),
        badge: BADGE_OF_INSTALLER,
    },
];
static RIGHTS_OF_WEBBOX: [Capability; SURFACES] = every_right_of_webbox();
static RIGHTS_OF_TLSBOX: [Capability; RIGHTS_TO_ENCRYPT] = every_right_of_tlsbox();
static VIEWS_OF_HOME: [View; 2] = [surface_to_draw(0), package_of(0)];
static VIEWS_OF_APPS: [[View; 5]; SURFACES] = every_view_of_an_app();
static RIGHTS_OF_HOME: [Capability; 3] = rights_of_surface(0);
static RIGHTS_OF_APPS: [[Capability; 6]; SURFACES] = every_right_of_an_app();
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
    INSTALLER_PROCESS + 1 + surface
}

pub const fn reads_messages_from_strangers(process: usize) -> bool {
    matches!(
        process,
        TEXTS_PROCESS | MODEM_PROCESS | NETBOX_PROCESS | TLSBOX_PROCESS | WEBBOX_PROCESS
    )
}

pub const fn is_app(process: usize) -> bool {
    process_of(0) <= process && process < process_of(SURFACES)
}

const fn own_regions() -> [Region; OWN_REGIONS] {
    let mut regions = [WINDOWS; OWN_REGIONS];
    regions[1] = DELIVERY_REGION;
    regions[2] = PACKAGES;
    regions[3] = MODEM_PAGE;
    regions[4] = LINES;
    regions[5] = PLACES_OF_INTERNET;
    regions[6] = PLACES_OF_PAGES;
    let mut surface = 0;
    while surface < SURFACES {
        regions[7 + surface] = region_of(surface);
        surface += 1;
    }
    regions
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

const fn place_of_internet(surface: usize) -> View {
    let place = if surface == 0 { 0 } else { surface as u64 - 1 };
    View {
        address: WINDOW_OF_INTERNET,
        region: PLACES_OF_INTERNET.part(place * PAGES_OF_PLACE, PAGES_OF_PLACE),
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: true,
    }
}

const fn every_right_of_tlsbox() -> [Capability; RIGHTS_TO_ENCRYPT] {
    let mut rights = [Capability::Empty; RIGHTS_TO_ENCRYPT];
    rights[RIGHTS_TO_ENCRYPT - 1] = Capability::Send {
        endpoint: endpoint_of(KEEPER_PROCESS),
        badge: BADGE_OF_TLSBOX,
    };
    rights[0] = receive_at(TLSBOX_PROCESS);
    rights[1] = call_netbox(NETBOX_PROCESS);
    let mut surface = 1;
    while surface < SURFACES {
        rights[1 + surface] = send_to(process_of(surface));
        surface += 1;
    }
    rights
}

const fn every_right_of_webbox() -> [Capability; SURFACES] {
    let mut rights = [Capability::Empty; SURFACES];
    rights[0] = receive_at(WEBBOX_PROCESS);
    let mut surface = 1;
    while surface < SURFACES {
        rights[surface] = send_to(process_of(surface));
        surface += 1;
    }
    rights
}

const fn every_view_of_an_app() -> [[View; 5]; SURFACES] {
    let mut views = [const { [DRAWING_TO_WRITE; 5] }; SURFACES];
    let mut surface = 0;
    while surface < SURFACES {
        let window = if surface == 0 { 0 } else { surface - 1 };
        views[surface] = [
            surface_to_draw(surface),
            window_of(window),
            package_of(surface),
            place_of_internet(surface),
            place_of_pages(window as u64),
        ];
        surface += 1;
    }
    views
}

const fn rights_of_surface(surface: usize) -> [Capability; 3] {
    [
        print_as(process_of(surface)),
        Capability::Send {
            endpoint: endpoint_of(SHELL_PROCESS),
            badge: Badge(surface as u64),
        },
        receive_at(process_of(surface)),
    ]
}

const fn every_right_of_an_app() -> [[Capability; 6]; SURFACES] {
    let mut rights = [[Capability::Empty; 6]; SURFACES];
    let mut surface = 0;
    while surface < SURFACES {
        let [console, shell, own] = rights_of_surface(surface);
        let keeper = Capability::Send {
            endpoint: endpoint_of(KEEPER_PROCESS),
            badge: Badge(surface as u64),
        };
        let internet = call_tlsbox(TLSBOX_PROCESS, Badge(surface as u64));
        let pages = Capability::Send {
            endpoint: endpoint_of(WEBBOX_PROCESS),
            badge: Badge(surface as u64),
        };
        rights[surface] = [console, shell, own, keeper, internet, pages];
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
    rights[6 + 2 * SURFACES] = send_to(SPEAKER_PROCESS);
    rights[7 + 2 * SURFACES] = supervise(SPEAKER_PROCESS);
    rights[8 + 2 * SURFACES] = supervise(DISPLAY_PROCESS);
    rights[9 + 2 * SURFACES] = supervise(TOUCH_PROCESS);
    rights[10 + 2 * SURFACES] = supervise(BUTTON_PROCESS);
    rights
}

const fn app(surface: usize) -> Entry {
    let is_home = surface == 0;
    Entry {
        urgency: if is_home {
            URGENCY_OF_SHELL
        } else {
            URGENCY_OF_APPS
        },
        pace: Pace::Swift,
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
    }
}

const fn updater() -> Entry {
    Entry {
        urgency: URGENCY_OF_APPS,
        marks_system: true,
        starts_stopped: true,
        ..service("updater", &UPDATER, &RIGHTS_OF_UPDATER)
    }
}

const fn installer() -> Entry {
    Entry {
        urgency: URGENCY_OF_APPS,
        guaranteed: INSTALLER_QUOTA,
        quota: INSTALLER_QUOTA,
        stack_pages: INSTALLER_STACK_PAGES,
        views: &VIEWS_OF_INSTALLER,
        replaces_other_system: true,
        argument: RUNNING_VERSION,
        starts_stopped: true,
        reports_to: Some(endpoint_of(KEEPER_PROCESS)),
        ..service("installer", &INSTALLER, &RIGHTS_OF_INSTALLER)
    }
}

const fn every_entry() -> [Entry; PROCESSES] {
    let mut entries = [const { console() }; PROCESSES];
    entries[DISPLAY_PROCESS] = Entry {
        reports_to: Some(endpoint_of(SHELL_PROCESS)),
        ..display()
    };
    entries[TOUCH_PROCESS] = Entry {
        reports_to: Some(endpoint_of(SHELL_PROCESS)),
        ..touch()
    };
    entries[BUTTON_PROCESS] = Entry {
        reports_to: Some(endpoint_of(SHELL_PROCESS)),
        ..button()
    };
    entries[DISK_PROCESS] = disk();
    entries[NETWORK_PROCESS] = Entry {
        granted: &RIGHTS_OF_DRIVER,
        reports_to: Some(endpoint_of(KEEPER_PROCESS)),
        ..network()
    };
    entries[SPEAKER_PROCESS] = Entry {
        reports_to: Some(endpoint_of(SHELL_PROCESS)),
        ..speaker()
    };
    let mut surface = 0;
    while surface < SURFACES {
        entries[process_of(surface)] = app(surface);
        surface += 1;
    }
    entries[STORE_PROCESS] = Entry {
        urgency: URGENCY_OF_SHELL,
        argument: WINDOW_COUNT as u64,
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
        argument: RUNNING_VERSION,
        reports_to: Some(endpoint_of(SHELL_PROCESS)),
        ..service("keeper", &KEEPER, &RIGHTS_OF_KEEPER)
    };
    entries[TEXTS_PROCESS] = Entry {
        urgency: URGENCY_OF_APPS,
        guaranteed: TEXTS_QUOTA,
        quota: TEXTS_QUOTA,
        stack_pages: TEXTS_STACK_PAGES,
        views: &VIEWS_OF_TEXTS,
        reports_to: Some(endpoint_of(KEEPER_PROCESS)),
        ..service("texts", &TEXTBOX, &RIGHTS_OF_TEXTS)
    };
    entries[MODEM_PROCESS] = Entry {
        urgency: URGENCY_OF_APPS,
        views: &VIEWS_OF_MODEM,
        reports_to: Some(endpoint_of(KEEPER_PROCESS)),
        ..service("modem", &MODEMBOX, &RIGHTS_OF_MODEM)
    };
    entries[NETBOX_PROCESS] = Entry {
        urgency: URGENCY_OF_APPS,
        reports_to: Some(endpoint_of(KEEPER_PROCESS)),
        ..netbox(&RIGHTS_OF_NETBOX)
    };
    entries[TLSBOX_PROCESS] = Entry {
        urgency: URGENCY_OF_APPS,
        reports_to: Some(endpoint_of(KEEPER_PROCESS)),
        ..tlsbox(ENCRYPTION_PROGRAM, WITH_KEEPER, &RIGHTS_OF_TLSBOX)
    };
    entries[WEBBOX_PROCESS] = Entry {
        reports_to: Some(endpoint_of(KEEPER_PROCESS)),
        ..webbox(&RIGHTS_OF_WEBBOX)
    };
    entries[UPDATER_PROCESS] = updater();
    entries[INSTALLER_PROCESS] = installer();
    entries[SHELL_PROCESS] = Entry {
        urgency: URGENCY_OF_SHELL,
        pace: Pace::Swift,
        guaranteed: SHELL_QUOTA,
        quota: SHELL_QUOTA,
        stack_pages: SHELL_STACK_PAGES,
        views: &VIEWS_OF_SHELL,
        ..service("shell", &SHELL_SERVICE, &RIGHTS_OF_SHELL)
    };
    let mut place = 0;
    while place < TAKEN_OVER.len() {
        let (process, program) = TAKEN_OVER[place];
        entries[process].program = program;
        place += 1;
    }
    entries
}
