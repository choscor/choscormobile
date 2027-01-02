#![no_std]
#![no_main]

use choscormobile_tlsbox::service::serve;
use choscormobile_user::heap::Heap;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

fn main(_: u64) {
    serve(&[]);
}
