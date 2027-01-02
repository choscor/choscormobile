#![no_std]
#![no_main]

use choscormobile_internet::internet::Reach;
use choscormobile_tlsbox::service::{Manager, serve};
use choscormobile_user::heap::Heap;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

fn main(_: u64) {
    serve(&[], Manager::Keeper(Reach::Internet));
}
