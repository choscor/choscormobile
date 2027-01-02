#![no_std]
#![expect(clippy::float_arithmetic, clippy::float_cmp)]

extern crate alloc;

pub mod address;
mod board;
pub mod css;
mod digest;
pub mod dom;
pub mod family;
pub mod fonts;
pub mod forms;
pub mod html;
pub mod layout;
pub mod page;
pub mod paint;
mod paths;
pub mod scripts;
pub mod shadow;
pub mod style;
pub mod svg;
pub mod tab;
pub mod woff;
pub mod xml;
