#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod arp;
mod checksum;
pub mod connection;
pub mod dhcp;
pub mod dns;
pub mod ethernet;
pub mod internet;
pub mod ip;
pub mod leasing;
pub mod lines;
pub mod name;
pub mod neighbors;
mod pipe;
pub mod places;
#[cfg(kani)]
mod proofs;
pub mod random;
mod reader;
mod resolver;
mod site;
mod table;
pub mod tcp;
pub mod time;
pub mod udp;
pub mod wire;
mod writer;
