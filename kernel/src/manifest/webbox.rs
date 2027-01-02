use super::tlsbox::PLACES_OF_INTERNET;
use super::{Entry, Region, URGENCY_OF_APPS, View, ViewAccess, service};
use crate::programs::WEBBOX;
use choscormobile_kcore::capability::Capability;
use choscormobile_kcore::cores::Pace;

const WEBBOX_QUOTA: u16 = 16_384;
const GUARANTEED_TO_WEBBOX: u16 = 1024;
const WEBBOX_STACK_PAGES: usize = 256;
const WINDOWS_OF_PAGES: u64 = 0x6C90_0000;
const WINDOW_OF_PAGES: u64 = 0x6C80_0000;
const PAGES_OF_PLACE: u64 = 33;
const PLACES: u64 = 6;
pub const PLACES_OF_PAGES: Region = Region::after(PLACES_OF_INTERNET, PLACES * PAGES_OF_PLACE);

static VIEWS_OF_WEBBOX: [View; 1] = [View {
    address: WINDOWS_OF_PAGES,
    region: PLACES_OF_PAGES,
    access: ViewAccess::ReadWrite,
    is_cleared_on_start: false,
}];

pub const fn place_of_pages(place: u64) -> View {
    View {
        address: WINDOW_OF_PAGES,
        region: PLACES_OF_PAGES.part(place * PAGES_OF_PLACE, PAGES_OF_PLACE),
        access: ViewAccess::ReadWrite,
        is_cleared_on_start: true,
    }
}

pub const fn webbox(rights: &'static [Capability]) -> Entry {
    Entry {
        urgency: URGENCY_OF_APPS,
        pace: Pace::Swift,
        guaranteed: GUARANTEED_TO_WEBBOX,
        quota: WEBBOX_QUOTA,
        stack_pages: WEBBOX_STACK_PAGES,
        views: &VIEWS_OF_WEBBOX,
        ..service("webbox", &WEBBOX, rights)
    }
}
