#![no_std]
#![expect(clippy::float_arithmetic, clippy::float_cmp)]

extern crate alloc;

pub mod atoms;
mod big;
mod code;
mod compile;
mod draft;
pub mod heap;
pub mod letters;
mod lexer;
mod library;
pub mod names;
pub mod numbers;
pub mod object;
mod parser;
mod pattern;
mod run;
pub mod shape;
mod speech;
mod table;
mod tree;

pub use library::{class, composed, method};
pub use run::{Call, Done, Engine, Found, Hint, Known, Mistake, Naming, Native, Own, Stop, Thrown};
