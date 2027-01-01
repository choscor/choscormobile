#![no_std]
#![expect(clippy::float_arithmetic)]

extern crate alloc;

mod canvas;
mod color;
mod font;
mod geometry;
mod layout;
mod num;
mod path;
mod scene;
mod screen;
mod text;
mod view;
mod wire;

pub use canvas::Canvas;
pub use color::{Color, Rgba, Theme};
pub use geometry::{Insets, PixelRect, Point, Rect, Size};
pub use screen::{Screen, Touch};
pub use view::{Action, Align, ButtonLook, Font, Kind, Style, View};
pub use wire::{WireError, decode};
