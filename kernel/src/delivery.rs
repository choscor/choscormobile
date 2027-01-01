use crate::firmware_settings::File;
use crate::manifest::{DELIVERY, Region};
use crate::memory::fill_shared;
use choscormobile_kcore::paging::PAGE_SIZE;

const DELIVERED_FILE: &[u8] = b"opt/choscormobile/delivery";

pub fn accept() {
    let Some((length_page, contents)) = DELIVERY.map(Region::split_first_page) else {
        return;
    };
    let Some(file) = File::find(DELIVERED_FILE) else {
        return;
    };
    let size = u64::from(file.size());
    if size > 0 && size <= contents.page_count() * PAGE_SIZE {
        file.read_into(contents.first_page());
        fill_shared(length_page, &size.to_le_bytes());
    }
}
