use std::fmt;
use std::time::Duration;

use choscormobile_luau::{Engine, Limits};
use choscormobile_ui::{
    Canvas, Event, KeyPress, Picture, PictureError, PixelRect, Screen, Size, Theme, Touch,
    WireError,
};

const LIMITS: Limits = Limits {
    memory: 64 << 20,
    steps: 20_000_000,
};
const LONGEST_GAP: u32 = 10_000;
const MOST_ROUNDS: usize = 8;
const RUNTIME: &str = "@choscormobile/runtime";
const KIT: [(&str, &str); 9] = [
    (
        "@choscormobile/motion",
        include_str!("../../sdk/motion.luau"),
    ),
    (
        "@choscormobile/drawing",
        include_str!("../../sdk/drawing.luau"),
    ),
    ("@choscormobile/env", include_str!("../../sdk/env.luau")),
    ("@choscormobile/task", include_str!("../../sdk/task.luau")),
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

#[derive(Clone, Debug, Default)]
pub struct Bundle {
    pub main: String,
    pub modules: Vec<(String, String)>,
    pub pictures: Vec<(String, Vec<u8>)>,
}

pub struct App {
    engine: Engine,
    screen: Screen,
    unseen: u32,
    sleeps: Option<u32>,
    is_active: bool,
}

#[derive(Debug)]
pub enum AppError {
    Code(choscormobile_luau::Error),
    Screen(WireError),
    Picture(String, PictureError),
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Code(error) => error.fmt(formatter),
            Self::Screen(error) => error.fmt(formatter),
            Self::Picture(name, error) => write!(formatter, "{name}: {error}"),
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
        let bundle = Bundle {
            main: source.into(),
            ..Bundle::default()
        };
        Self::open(&bundle, screen)
    }

    pub fn open(bundle: &Bundle, mut screen: Screen) -> Result<Self, AppError> {
        let mut engine = Engine::new(LIMITS)?;
        for (name, source) in KIT {
            engine.add(name, source)?;
        }
        engine.add("app", &bundle.main)?;
        for (name, source) in &bundle.modules {
            engine.add(&format!("app/{name}"), source)?;
        }
        let mut names = String::new();
        for (name, file) in &bundle.pictures {
            let picture =
                Picture::decode(file).map_err(|error| AppError::Picture(name.clone(), error))?;
            screen.add_picture(name, picture);
            names.push_str(name);
            names.push('\n');
        }
        let mut app = Self {
            engine,
            screen,
            unseen: 0,
            sleeps: None,
            is_active: true,
        };
        app.surround()?;
        app.run("start", names.as_bytes())?;
        app.settle()?;
        Ok(app)
    }

    pub fn touch(&mut self, touch: Touch) -> Result<(), AppError> {
        let events = self.screen.touch(touch);
        self.deliver(&events)
    }

    pub fn set_theme(&mut self, theme: Theme) -> Result<(), AppError> {
        self.screen.set_theme(theme);
        self.surround()
    }

    pub fn set_text_scale(&mut self, text_scale: f32) -> Result<(), AppError> {
        self.screen.set_text_scale(text_scale);
        self.surround()
    }

    pub fn resize(&mut self, size: Size) -> Result<(), AppError> {
        self.screen.resize(size);
        self.surround()
    }

    pub fn set_active(&mut self, is_active: bool) -> Result<(), AppError> {
        self.is_active = is_active;
        self.surround()
    }

    fn surround(&mut self) -> Result<(), AppError> {
        let Size { width, height } = self.screen.size();
        let theme = match self.screen.theme() {
            Theme::Light => "light",
            Theme::Dark => "dark",
        };
        let phase = if self.is_active {
            "active"
        } else {
            "background"
        };
        let text = format!(
            "theme={theme} width={width} height={height} scale={} textSize={} phase={phase}",
            self.screen.scale(),
            self.screen.text_scale(),
        );
        self.run("surround", text.as_bytes())?;
        self.settle()
    }

    pub fn type_key(&mut self, key: &KeyPress) -> Result<(), AppError> {
        let events = self.screen.type_key(key);
        self.deliver(&events)
    }

    pub fn advance(&mut self, milliseconds: u32) -> Result<(), AppError> {
        let mut left = milliseconds;
        while let Some(sleeps) = self.sleeps.filter(|&sleeps| sleeps <= left) {
            self.pass(sleeps)?;
            left -= sleeps;
            self.catch_up()?;
            self.settle()?;
        }
        self.pass(left)
    }

    fn pass(&mut self, milliseconds: u32) -> Result<(), AppError> {
        self.screen.advance(milliseconds);
        self.unseen = self.unseen.saturating_add(milliseconds);
        self.sleeps = self
            .sleeps
            .map(|sleeps| sleeps.saturating_sub(milliseconds));
        self.settle()
    }

    fn catch_up(&mut self) -> Result<(), AppError> {
        let elapsed = core::mem::take(&mut self.unseen);
        self.run("wake", &elapsed.to_le_bytes())
    }

    fn receive(&mut self, event: &Event) -> Result<(), AppError> {
        if self.unseen > 0 {
            self.catch_up()?;
        }
        self.run("receive", &choscormobile_ui::encode(event))
    }

    pub fn advance_by(&mut self, elapsed: Duration) -> Result<u32, AppError> {
        let milliseconds = u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX);
        self.advance(milliseconds.min(LONGEST_GAP))?;
        Ok(milliseconds)
    }

    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.screen.is_moving()
    }

    #[must_use]
    pub fn next_change(&self) -> Option<u32> {
        if self.is_moving() {
            Some(0)
        } else {
            self.sleeps
        }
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
            self.receive(event)?;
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
                self.receive(report)?;
            }
        }
        Ok(())
    }

    fn run(&mut self, entry: &str, argument: &[u8]) -> Result<(), AppError> {
        let answer = self.engine.call(RUNTIME, entry, argument)?;
        let (sleeps, frame) = answer
            .split_first_chunk()
            .ok_or(AppError::Screen(WireError::CutShort))?;
        self.sleeps = Some(u32::from_le_bytes(*sleeps)).filter(|&sleeps| sleeps != u32::MAX);
        if !frame.is_empty() {
            self.screen.show(choscormobile_ui::decode(frame)?);
        }
        Ok(())
    }
}
