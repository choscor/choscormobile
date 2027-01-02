use super::{
    Entry, NET_RECEIVED, NET_TO_SEND, Region, SOUND_SAMPLES, View, ViewAccess, endpoint_of, service,
};
use crate::programs::NETBOX;
use choscormobile_kcore::capability::{Badge, Capability, ProcessId};

const NETBOX_QUOTA: u16 = 768;
const NETBOX_STACK_PAGES: usize = 32;
const NET_RECEIVED_ADDRESS: u64 = 0x6C10_0000;
const NET_TO_SEND_ADDRESS: u64 = 0x6C20_0000;
const LINES_ADDRESS: u64 = 0x6C30_0000;
const LINES_PAGES: u64 = 8;
const BADGE_OF_CLIENT: Badge = Badge(1);
pub const LINES: Region = Region::after(SOUND_SAMPLES, LINES_PAGES);

pub const VIEW_OF_LINES: View = View {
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

pub const fn netbox(rights: &'static [Capability]) -> Entry {
    Entry {
        guaranteed: NETBOX_QUOTA,
        quota: NETBOX_QUOTA,
        stack_pages: NETBOX_STACK_PAGES,
        views: &VIEWS_OF_NETBOX,
        ..service("netbox", &NETBOX, rights)
    }
}

pub const fn call_netbox(process: usize) -> Capability {
    Capability::Send {
        endpoint: endpoint_of(process),
        badge: BADGE_OF_CLIENT,
    }
}

pub const fn supervise(process: usize) -> Capability {
    Capability::Supervise {
        process: ProcessId::from_index(process),
    }
}
