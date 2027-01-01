use std::fmt;
use std::time::Duration;

use luau::{Engine, Limits};
use ui::{Canvas, Event, KeyPress, PixelRect, Screen, Touch, WireError};

const LIMITS: Limits = Limits {
    memory: 64 << 20,
    steps: 20_000_000,
};
const RUNTIME: &str = "@choscor/runtime";
const KIT: [(&str, &str); 5] = [
    ("@choscor/reactive", include_str!("../../sdk/reactive.luau")),
    ("@choscor/view", include_str!("../../sdk/view.luau")),
    ("@choscor/controls", include_str!("../../sdk/controls.luau")),
    ("@choscor/ui", include_str!("../../sdk/ui.luau")),
    (RUNTIME, include_str!("../../sdk/runtime.luau")),
];

pub struct App {
    engine: Engine,
    screen: Screen,
}

#[derive(Debug)]
pub enum AppError {
    Code(luau::Error),
    Screen(WireError),
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Code(error) => error.fmt(formatter),
            Self::Screen(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for AppError {}

impl From<luau::Error> for AppError {
    fn from(error: luau::Error) -> Self {
        Self::Code(error)
    }
}

impl From<WireError> for AppError {
    fn from(error: WireError) -> Self {
        Self::Screen(error)
    }
}

impl App {
    pub fn start(source: &str, screen: Screen) -> Result<Self, AppError> {
        let mut engine = Engine::new(LIMITS)?;
        for (name, source) in KIT {
            engine.add(name, source)?;
        }
        engine.add("app", source)?;
        let mut app = Self { engine, screen };
        app.run("start", &[])?;
        Ok(app)
    }

    pub fn touch(&mut self, touch: Touch) -> Result<(), AppError> {
        let events = self.screen.touch(touch);
        self.deliver(&events)
    }

    pub fn type_key(&mut self, key: &KeyPress) -> Result<(), AppError> {
        let events = self.screen.type_key(key);
        self.deliver(&events)
    }

    pub fn advance(&mut self, milliseconds: u32) {
        self.screen.advance(milliseconds);
    }

    pub fn advance_by(&mut self, elapsed: Duration) -> u32 {
        let milliseconds = u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX);
        self.advance(milliseconds);
        milliseconds
    }

    #[must_use]
    pub const fn is_moving(&self) -> bool {
        self.screen.is_moving()
    }

    pub fn take_damage(&mut self) -> PixelRect {
        self.screen.take_damage()
    }

    pub fn take_log(&mut self) -> String {
        self.engine.take_log()
    }

    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        self.screen.canvas()
    }

    #[must_use]
    pub fn memory_used(&self) -> usize {
        self.engine.memory_used()
    }

    fn deliver(&mut self, events: &[Event]) -> Result<(), AppError> {
        for event in events {
            self.run("receive", &ui::encode(event))?;
        }
        Ok(())
    }

    fn run(&mut self, entry: &str, argument: &[u8]) -> Result<(), AppError> {
        let frame = self.engine.call(RUNTIME, entry, argument)?;
        if !frame.is_empty() {
            self.screen.show(ui::decode(&frame)?);
        }
        Ok(())
    }
}
