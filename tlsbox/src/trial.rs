#![no_std]
#![no_main]

use choscormobile_tlsbox::service::serve;
use choscormobile_user::heap::Heap;

const TEST_AUTHORITY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/test-authority.der"));

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

fn main(_: u64) {
    serve(TEST_AUTHORITY);
}
