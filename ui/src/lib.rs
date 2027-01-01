#![no_std]
#![expect(clippy::float_arithmetic)]

extern crate alloc;

mod canvas;
mod color;
mod font;
mod geometry;
mod icon;
mod keyboard;
mod layout;
mod motion;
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
pub use icon::Icon;
pub use keyboard::Press as KeyPress;
pub use motion::{Curve, Pose, Transition};
pub use screen::{Event, Press, Screen, Touch};
pub use view::{
    Align, Axis, Border, Field, Font, Key, Keyboard, Kind, Limits, Style, TouchUse, View, Weight,
};
pub use wire::{WireError, decode, encode};
