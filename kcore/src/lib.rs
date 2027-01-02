#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(verus_keep_ghost, feature(proc_macro_hygiene))]

pub mod abi;
pub mod budgets;
pub mod capability;
pub mod cores;
pub mod device_tree;
pub mod frames;
pub mod guarded;
pub mod guessing;
pub mod interrupts;
pub mod invariants;
pub mod paging;
pub mod queue;
pub mod random;
pub mod spaces;
pub mod system;
pub mod waits;

#[cfg(kani)]
mod proofs;

#[cfg(verus_keep_ghost)]
#[path = "../../proofs/messaging.rs"]
pub mod messaging;
#[cfg(verus_keep_ghost)]
pub mod model;
#[cfg(verus_keep_ghost)]
pub mod ownership;
#[cfg(verus_keep_ghost)]
pub mod words;
