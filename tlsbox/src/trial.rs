#![no_std]
#![no_main]

use choscormobile_internet::internet::Reach;
use choscormobile_tlsbox::service::{Manager, serve};
use choscormobile_user::heap::Heap;

const TEST_AUTHORITY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/test-authority.der"));

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

const WITH_KEEPER: u64 = 1;

fn main(argument: u64) {
    let manager = if argument == WITH_KEEPER {
        Manager::Keeper(Reach::NearbyToo)
    } else {
        Manager::Checks
    };
    serve(TEST_AUTHORITY, manager);
}
