#![no_std]

extern crate alloc;

pub mod bits;
mod brotli;
mod deflate;
mod words;

pub use brotli::brotli;
pub use deflate::{gzip, inflate, zlib};
