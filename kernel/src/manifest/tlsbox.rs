use super::netbox::{LINES, VIEW_OF_LINES};
use super::{Entry, Region, View, ViewAccess, endpoint_of, service};
use crate::programs::Program;
use choscormobile_kcore::capability::{Badge, Capability};

const TLSBOX_QUOTA: u16 = 1536;
const TLSBOX_STACK_PAGES: usize = 32;
const WINDOWS_OF_INTERNET: u64 = 0x6C50_0000;
const PLACES: u64 = 8;
pub const WINDOW_OF_INTERNET: u64 = 0x6C40_0000;
pub const PAGES_OF_PLACE: u64 = 4;
pub const MANAGER_OF_INTERNET: Badge = Badge(1 << 32);
pub const PLACES_OF_INTERNET: Region = Region::after(LINES, PLACES * PAGES_OF_PLACE);

static VIEWS_OF_TLSBOX: [View; 2] = [
    VIEW_OF_LINES,
    View {
        address: WINDOWS_OF_INTERNET,
        region: PLACES_OF_INTERNET,
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: false,
    },
];

pub const fn tlsbox(
    program: &'static Program,
    manager: u64,
    rights: &'static [Capability],
) -> Entry {
    Entry {
        argument: manager,
        guaranteed: TLSBOX_QUOTA,
        quota: TLSBOX_QUOTA,
        stack_pages: TLSBOX_STACK_PAGES,
        views: &VIEWS_OF_TLSBOX,
        ..service("tlsbox", program, rights)
    }
}

pub const fn call_tlsbox(process: usize, badge: Badge) -> Capability {
    Capability::Send {
        endpoint: endpoint_of(process),
        badge,
    }
}
