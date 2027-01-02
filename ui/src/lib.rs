#![no_std]
#![expect(clippy::float_arithmetic)]

extern crate alloc;

mod bend;
mod canvas;
mod color;
mod comfort;
mod drawing;
mod effect;
mod font;
mod frame;
mod geometry;
mod icon;
mod inflate;
mod jpeg;
mod keyboard;
mod layout;
mod motion;
mod num;
mod paint;
mod path;
mod picture;
mod scene;
mod screen;
mod spoken;
mod telex;
mod text;
mod view;
mod wire;
mod words;

pub use canvas::Canvas;
pub use color::{Color, Rgba, Theme};
pub use comfort::Comfort;
pub use drawing::{Cap, Drawing, Join, Outline, Step, Stroke};
pub use effect::{Blending, Effects};
pub use frame::read_frame;
pub use geometry::{Insets, PixelRect, Point, Rect, Size};
pub use icon::Icon;
pub use keyboard::Press as KeyPress;
pub use motion::{Curve, Pose, Timing, Transition};
pub use paint::{Gradient, Spread};
pub use picture::{Picture, PictureError, PictureLimits};
pub use screen::{Clip, Event, Pace, Press, Screen, Touch};
pub use spoken::Spoken;
pub use text::{Dots, dots_of};
pub use view::{
    Align, Axis, Border, Capitals, Field, Font, Key, Keyboard, Kind, Limits, Role, Style, Submit,
    TouchUse, View, Weight,
};
pub use wire::{WireError, decode, encode};
pub use words::Language;
