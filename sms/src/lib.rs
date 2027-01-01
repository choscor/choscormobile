#![no_std]
#![forbid(unsafe_code)]

pub mod address;
pub mod alphabet;
pub mod body;
pub mod coding;
mod header;
pub mod outgoing;
#[cfg(kani)]
mod proofs;
mod reader;
pub mod text;
pub mod time;
pub mod transfer;
mod vietnam;
mod writer;
