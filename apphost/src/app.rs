use std::fmt;
use std::time::Duration;

use choscormobile_luau::{Engine, Limits};
use choscormobile_ui::{Canvas, Event, KeyPress, PixelRect, Screen, Touch, WireError};

const LIMITS: Limits = Limits {
    memory: 64 << 20,
    steps: 20_000_000,
};
const MOST_ROUNDS: usize = 8;
const RUNTIME: &str = "@choscormobile/runtime";
const KIT: [(&str, &str); 6] = [
    (
        "@choscormobile/motion",
        include_str!("../../sdk/motion.luau"),
    ),
    (
        "@choscormobile/reactive",
        include_str!("../../sdk/reactive.luau"),
    ),
    ("@choscormobile/view", include_str!("../../sdk/view.luau")),
    (
        "@choscormobile/controls",
        include_str!("../../sdk/controls.luau"),
    ),
    ("@choscormobile/ui", include_str!("../../sdk/ui.luau")),
    (RUNTIME, include_str!("../../sdk/runtime.luau")),
];

pub struct App {
    engine: Engine,
    screen: Screen,
}

#[derive(Debug)]
pub enum AppError {
    Code(choscormobile_luau::Error),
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

impl From<choscormobile_luau::Error> for AppError {
    fn from(error: choscormobile_luau::Error) -> Self {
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
        app.settle()?;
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

    pub fn advance(&mut self, milliseconds: u32) -> Result<(), AppError> {
        self.screen.advance(milliseconds);
        self.settle()
    }

    pub fn advance_by(&mut self, elapsed: Duration) -> Result<u32, AppError> {
        let milliseconds = u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX);
        self.advance(milliseconds)?;
        Ok(milliseconds)
    }

    #[must_use]
    pub fn is_moving(&self) -> bool {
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
            self.run("receive", &choscormobile_ui::encode(event))?;
        }
        self.settle()
    }

    fn settle(&mut self) -> Result<(), AppError> {
        for _ in 0..MOST_ROUNDS {
            let reports = self.screen.take_reports();
            if reports.is_empty() {
                break;
            }
            for report in &reports {
                self.run("receive", &choscormobile_ui::encode(report))?;
            }
        }
        Ok(())
    }

    fn run(&mut self, entry: &str, argument: &[u8]) -> Result<(), AppError> {
        let frame = self.engine.call(RUNTIME, entry, argument)?;
        if !frame.is_empty() {
            self.screen.show(choscormobile_ui::decode(&frame)?);
        }
        Ok(())
    }
}
