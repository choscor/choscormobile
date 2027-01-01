#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod address;
pub mod alphabet;
pub mod body;
pub mod client;
pub mod coding;
pub mod desk;
mod header;
pub mod journal;
pub mod line;
pub mod outbox;
pub mod outgoing;
pub mod pile;
#[cfg(kani)]
mod proofs;
mod reader;
pub mod service;
pub mod text;
pub mod time;
pub mod transfer;
mod vietnam;
mod writer;
