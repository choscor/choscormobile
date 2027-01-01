use std::io;
use std::time::Duration;

use choscormobile_ui::{Canvas, KeyPress, PixelRect, Touch};

use crate::app::{App, AppError};

pub trait Device {
    fn touch(&mut self, touch: Touch) -> Result<(), AppError>;
    fn type_key(&mut self, key: &KeyPress) -> Result<(), AppError>;
    fn press(&mut self, keys: &str) -> Result<(), AppError>;
    fn advance(&mut self, milliseconds: u32) -> Result<(), AppError>;
    fn next_change(&self) -> Option<u32>;
    fn take_damage(&mut self) -> PixelRect;
    fn canvas(&self) -> &Canvas;
    fn finish(&mut self) -> io::Result<()>;
}

pub struct Alone<After> {
    pub app: App,
    pub after: After,
}

impl<After: FnMut(&mut App) -> io::Result<()>> Device for Alone<After> {
    fn touch(&mut self, touch: Touch) -> Result<(), AppError> {
        self.app.touch(touch)
    }

    fn type_key(&mut self, key: &KeyPress) -> Result<(), AppError> {
        self.app.type_key(key)
    }

    fn press(&mut self, keys: &str) -> Result<(), AppError> {
        self.app.press(keys)
    }

    fn advance(&mut self, milliseconds: u32) -> Result<(), AppError> {
        self.app
            .advance_by(Duration::from_millis(milliseconds.into()))?;
        Ok(())
    }

    fn next_change(&self) -> Option<u32> {
        self.app.next_change()
    }

    fn take_damage(&mut self) -> PixelRect {
        self.app.take_damage()
    }

    fn canvas(&self) -> &Canvas {
        self.app.canvas()
    }

    fn finish(&mut self) -> io::Result<()> {
        print!("{}", self.app.take_log());
        (self.after)(&mut self.app)
    }
}
