#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod client;
pub mod service;

const MANAGER: u64 = 1 << 32;
const WINDOW_BYTES: usize = choscormobile_tls::wire::MOST_BYTES_AT_ONCE;
