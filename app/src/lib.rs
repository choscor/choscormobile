#![no_std]

extern crate alloc;

use alloc::borrow::ToOwned as _;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Write as _};
use core::ops::BitOr;
use core::time::Duration;

use choscormobile_luau::{Engine, Limits};
use choscormobile_package::{LiveCard, split_sized, unpack};
use choscormobile_shell::Preferences;
use choscormobile_ui::{
    Canvas, Clip, Comfort, Event, Insets, Key, KeyPress, Language, Picture, PictureError,
    PictureLimits, PixelRect, Screen, Size, Spoken, Theme, Touch, WireError, read_frame,
};

mod fetches;
mod files;
mod hand;
mod pages;
mod preferences;
mod program;
mod shown;
mod texts;

pub use choscormobile_catalog::{LONGEST_FILE_NAME, is_file_name};
pub use choscormobile_package::{About, Control, Extent, Package, Saved, Widget, pack, unpack_all};
pub use fetches::{Access, Failure, Fetches, Internet, LONGEST_SILENCE, Line, Received};
pub use files::{Files, MOST_FILE_BYTES};
pub use hand::{Contact, Hand};
pub use texts::{ArrivedText, Texts};

const LIMITS: Limits = Limits {
    memory: 64 << 20,
    steps: 20_000_000,
};
const LONGEST_GAP: u32 = 10_000;
const LONGEST_CATCH_UP: u32 = 120_000;
const MOST_SAVED: usize = 1 << 20;
const MOST_REQUESTS: usize = 64;
const MOST_GIVEN: usize = 64;
const ROOM_FOR_PICTURES: usize = 40 << 20;
const MOST_PICTURE_PIXELS: usize = 1 << 21;
const MOST_REQUEST_BYTES: usize = 4 << 20;
const MOST_PAGE_BYTES: usize = 9 << 20;
const MOST_ROUNDS: usize = 8;
const RUNTIME: &str = "@choscormobile/runtime";
pub const HOME_KIT: (&str, &str) = ("@choscormobile/home", include_str!("../../sdk/home.luau"));
pub const KIT: [(&str, &str); 23] = [
    (
        "@choscormobile/motion",
        include_str!("../../sdk/motion.luau"),
    ),
    (
        "@choscormobile/drawing",
        include_str!("../../sdk/drawing.luau"),
    ),
    (
        "@choscormobile/system",
        include_str!("../../sdk/system.luau"),
    ),
    ("@choscormobile/env", include_str!("../../sdk/env.luau")),
    ("@choscormobile/words", include_str!("../../sdk/words.luau")),
    ("@choscormobile/task", include_str!("../../sdk/task.luau")),
    (
        "@choscormobile/reactive",
        include_str!("../../sdk/reactive.luau"),
    ),
    ("@choscormobile/saved", include_str!("../../sdk/saved.luau")),
    ("@choscormobile/dates", include_str!("../../sdk/dates.luau")),
    ("@choscormobile/view", include_str!("../../sdk/view.luau")),
    (
        "@choscormobile/charts",
        include_str!("../../sdk/charts.luau"),
    ),
    ("@choscormobile/rich", include_str!("../../sdk/rich.luau")),
    ("@choscormobile/keys", include_str!("../../sdk/keys.luau")),
    ("@choscormobile/drops", include_str!("../../sdk/drops.luau")),
    (
        "@choscormobile/controls",
        include_str!("../../sdk/controls.luau"),
    ),
    ("@choscormobile/menus", include_str!("../../sdk/menus.luau")),
    (
        "@choscormobile/panels",
        include_str!("../../sdk/panels.luau"),
    ),
    ("@choscormobile/more", include_str!("../../sdk/more.luau")),
    ("@choscormobile/steps", include_str!("../../sdk/steps.luau")),
    (
        "@choscormobile/widgets",
        include_str!("../../sdk/widgets.luau"),
    ),
    ("@choscormobile/web", include_str!("../../sdk/web.luau")),
    ("@choscormobile/ui", include_str!("../../sdk/ui.luau")),
    (RUNTIME, include_str!("../../sdk/runtime.luau")),
];

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub modules: Vec<(String, Vec<u8>)>,
    pub pictures: Vec<(String, Vec<u8>)>,
    pub saved: Saved,
    pub clock: Clock,
    pub seed: u32,
    pub is_picking: bool,
    pub offered: Option<String>,
    pub preferences: Option<Preferences>,
}

const CODE: &str = "code:";
const PICTURE: &str = "picture:";

impl Program {
    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let code = self.modules.iter().map(|part| (CODE, part));
        let pictures = self.pictures.iter().map(|part| (PICTURE, part));
        let parts = code.chain(pictures);
        let parts = parts.map(|(kind, (name, bytes))| (format!("{kind}{name}"), bytes.clone()));
        pack(&parts.collect())
    }

    #[must_use]
    pub fn unpack(bytes: &[u8]) -> Option<Self> {
        let mut program = Self::default();
        for (name, bytes) in unpack_all(bytes)? {
            if let Some(name) = name.strip_prefix(CODE) {
                program.modules.push((name.to_owned(), bytes));
            } else {
                let name = name.strip_prefix(PICTURE)?;
                program.pictures.push((name.to_owned(), bytes));
            }
        }
        Some(program)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    pub milliseconds: u64,
    pub zone_minutes: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Setting {
    ReduceMotion,
    ReduceTransparency,
    BoldText,
    MoreContrast,
    WithoutColor,
    ShowBorders,
    ReduceFlashing,
    InvertColors,
    StillPictures,
    ScreenReader,
    SwitchControl,
    LowPower,
    Dimmed,
    ScreenCaptured,
    Telex,
}

impl Setting {
    const ALL: [(Self, &str); 15] = [
        (Self::ReduceMotion, "reduceMotion"),
        (Self::ReduceTransparency, "reduceTransparency"),
        (Self::BoldText, "boldText"),
        (Self::MoreContrast, "moreContrast"),
        (Self::WithoutColor, "differentiateWithoutColor"),
        (Self::ShowBorders, "showBorders"),
        (Self::ReduceFlashing, "reduceFlashing"),
        (Self::InvertColors, "invertColors"),
        (Self::StillPictures, "stillPictures"),
        (Self::ScreenReader, "screenReader"),
        (Self::SwitchControl, "switchControl"),
        (Self::LowPower, "lowPower"),
        (Self::Dimmed, "dimmed"),
        (Self::ScreenCaptured, "screenCaptured"),
        (Self::Telex, "telex"),
    ];

    const fn comfort(self) -> Comfort {
        match self {
            Self::ReduceMotion => Comfort::LESS_MOTION,
            Self::ReduceTransparency => Comfort::SOLID,
            Self::BoldText => Comfort::BOLD,
            Self::MoreContrast => Comfort::CONTRAST,
            _ => Comfort::NONE,
        }
    }
}

pub struct App {
    engine: Engine,
    screen: Screen,
    unseen: u32,
    sleeps: Option<u32>,
    is_active: bool,
    settings: BTreeSet<Setting>,
    preferences: Option<Preferences>,
    shown: Vec<shown::Shown>,
    cards: Vec<LiveCard>,
    clock: Clock,
    saved: Saved,
    has_saved: bool,
    requests: Vec<Request>,
    refused: Vec<u32>,
    given: BTreeMap<String, usize>,
    gifts: u32,
    notes: String,
    drawn: Vec<(u32, Option<Picture>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub number: u32,
    pub kind: String,
    pub text: String,
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub enum AppError {
    Code(choscormobile_luau::Error),
    Screen(WireError),
    Picture(String, PictureError),
    TooMuchSaved,
    DamagedPackage,
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Code(error) => error.fmt(formatter),
            Self::Screen(error) => error.fmt(formatter),
            Self::TooMuchSaved => formatter.write_str("the app saved more than 1 MiB"),
            Self::DamagedPackage => formatter.write_str("the app's package is damaged"),
            Self::Picture(name, error) => write!(formatter, "{name}: {error}"),
        }
    }
}

impl core::error::Error for AppError {}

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
    pub fn open(program: &Program, mut screen: Screen) -> Result<Self, AppError> {
        let mut engine = Engine::new(LIMITS)?;
        for (name, bytecode) in &program.modules {
            engine.load(name, bytecode)?;
        }
        let mut names = String::new();
        for (name, file) in &program.pictures {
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
            settings: BTreeSet::new(),
            preferences: None,
            shown: Vec::new(),
            cards: Vec::new(),
            clock: program.clock,
            saved: program.saved.clone(),
            has_saved: false,
            requests: Vec::new(),
            refused: Vec::new(),
            given: BTreeMap::new(),
            gifts: 0,
            notes: String::new(),
            drawn: Vec::new(),
        };
        if let Some(preferences) = program.preferences {
            app.follow(preferences);
        }
        let saved = pack(&app.saved);
        app.run("restore", &saved)?;
        app.run("seed", &program.seed.to_le_bytes())?;
        if program.is_picking {
            app.run(
                "pick",
                program.offered.as_deref().unwrap_or_default().as_bytes(),
            )?;
        }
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

    pub fn set_insets(&mut self, insets: Insets) -> Result<(), AppError> {
        self.screen.set_insets(insets);
        self.surround()
    }

    pub fn set_active(&mut self, is_active: bool) -> Result<(), AppError> {
        self.is_active = is_active;
        self.surround()
    }

    pub fn set_clock(&mut self, clock: Clock) -> Result<(), AppError> {
        self.clock = clock;
        self.follow_the_sun();
        self.turn_widgets();
        self.end_cards()?;
        self.surround()
    }

    pub fn set_language(&mut self, language: Language) -> Result<(), AppError> {
        self.screen.set_language(language);
        self.surround()
    }

    pub fn set_setting(&mut self, setting: Setting, is_on: bool) -> Result<(), AppError> {
        self.choose(setting, is_on);
        self.surround()
    }

    fn choose(&mut self, setting: Setting, is_on: bool) {
        if is_on {
            self.settings.insert(setting);
        } else {
            self.settings.remove(&setting);
        }
        let chosen = self.settings.iter().map(|setting| setting.comfort());
        let comfort = chosen.fold(Comfort::NONE, BitOr::bitor);
        if comfort != self.screen.comfort() {
            self.screen.set_comfort(comfort);
        }
        self.screen
            .set_telex(self.settings.contains(&Setting::Telex));
    }

    pub fn tell(&mut self, name: &str, text: &str) -> Result<(), AppError> {
        self.run("tell", format!("{name}\n{text}").as_bytes())?;
        self.settle()
    }

    pub fn open_link(&mut self, link: &str) -> Result<(), AppError> {
        self.run("link", link.as_bytes())?;
        self.settle()
    }

    pub fn use_control(&mut self, name: &str) -> Result<(), AppError> {
        self.run("control", name.as_bytes())?;
        self.settle()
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
        let insets = self.screen.insets();
        let mut text = format!(
            "safeTop={} safeBottom={} safeLeading={} safeTrailing={} theme={theme} width={width} height={height} scale={} textSize={} phase={phase} clock={} zone={} locale={}",
            insets.top,
            insets.bottom,
            insets.leading,
            insets.trailing,
            self.screen.scale(),
            self.screen.text_scale(),
            self.clock.milliseconds,
            self.clock.zone_minutes,
            self.screen.language().code(),
        );
        for (setting, name) in Setting::ALL {
            let value = self.settings.contains(&setting);
            let _ = write!(text, " {name}={value}");
        }
        self.run("surround", text.as_bytes())?;
        self.settle()
    }

    pub fn add_frame(&mut self, name: &str, view: &[u8]) -> Result<(), WireError> {
        self.screen.remove_frame(name);
        self.screen.add_frame(name, read_frame(view)?);
        Ok(())
    }

    pub fn remove_frame(&mut self, name: &str) {
        self.screen.remove_frame(name);
    }

    pub const fn saved(&self) -> &Saved {
        &self.saved
    }

    pub fn take_saved(&mut self) -> Option<&Saved> {
        core::mem::take(&mut self.has_saved).then_some(&self.saved)
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        core::mem::take(&mut self.requests)
    }

    #[must_use]
    pub fn spoken(&self) -> Vec<Spoken> {
        self.screen.spoken()
    }

    pub fn activate(&mut self, key: Key) -> Result<(), AppError> {
        let events = self.screen.activate(key);
        self.deliver(&events)
    }

    pub fn listen(&mut self, place: Option<Key>) -> Result<(), AppError> {
        let events = self.screen.listen(place);
        self.deliver(&events)
    }

    pub fn adjust(&mut self, key: Key, up: bool) -> Result<(), AppError> {
        let events = self.screen.adjust(key, up);
        self.deliver(&events)
    }

    fn note(&mut self, mut asked: &[u8]) -> Result<(), AppError> {
        while !asked.is_empty() {
            let (mut request, rest) =
                read_request(asked).ok_or(AppError::Screen(WireError::CutShort))?;
            match request.kind.as_str() {
                "widgets" => {
                    let widgets = Widget::read_all(&request.data).unwrap_or_default();
                    request.data = self.check_widgets(widgets);
                }
                "live" => {
                    let cards = Widget::read_live(&request.data).unwrap_or_default();
                    request.data = self.check_widgets(cards);
                }
                "controls" if Control::read_all(&request.data).is_none() => {
                    self.notes
                        .push_str("the quick controls need icons that the system has\n");
                    request.data.clear();
                }
                _ => {}
            }
            if request.kind == "render" {
                let picture = self.render(&request.text, &request.data)?;
                self.drawn.push((request.number, picture));
            } else if request.kind == "forgetPicture" {
                if self.given.remove(&request.text).is_some() {
                    self.screen.remove_picture(&request.text);
                }
            } else if self.has_room(&request) {
                self.requests.push(request);
            } else if request.number != 0 {
                self.refused.push(request.number);
            }
            asked = rest;
        }
        Ok(())
    }

    fn check_widgets(&mut self, mut widgets: Vec<Widget>) -> Vec<u8> {
        for widget in &mut widgets {
            for face in &mut widget.faces {
                face.moments.retain(|moment| {
                    let problem = read_frame(&moment.view).err();
                    if let Some(problem) = &problem {
                        let _ = writeln!(self.notes, "the widget '{}': {problem}", widget.name);
                    }
                    problem.is_none()
                });
            }
        }
        Widget::write_all(&widgets)
    }

    fn has_room(&self, request: &Request) -> bool {
        let held = self.requests.iter().chain([request]);
        let bytes: usize = held
            .map(|request| request.kind.len() + request.text.len() + request.data.len())
            .sum();
        let most = if request.is_about_pages() {
            MOST_PAGE_BYTES
        } else {
            MOST_REQUEST_BYTES
        };
        self.requests.len() < MOST_REQUESTS && bytes <= most
    }

    fn keep(&mut self, mut changes: &[u8]) -> Result<(), AppError> {
        while !changes.is_empty() {
            let (name, value, rest) =
                unpack(changes).ok_or(AppError::Screen(WireError::CutShort))?;
            self.saved.insert(name, value);
            self.has_saved = true;
            changes = rest;
        }
        let used: usize = self
            .saved
            .iter()
            .map(|(name, value)| name.len() + value.len())
            .sum();
        if used > MOST_SAVED {
            return Err(AppError::TooMuchSaved);
        }
        Ok(())
    }

    pub fn answer(&mut self, number: u32, parts: &[&[u8]]) -> Result<(), AppError> {
        let whole: usize = parts.iter().map(|part| size_of::<u32>() + part.len()).sum();
        let mut answered = Vec::with_capacity(size_of::<u32>() + whole);
        answered.extend(number.to_le_bytes());
        for part in parts {
            answered.extend(u32::try_from(part.len()).unwrap_or(0).to_le_bytes());
            answered.extend(*part);
        }
        self.run("answer", &answered)?;
        self.settle()
    }

    pub fn answer_with(&mut self, number: u32, parts: &[Vec<u8>]) -> Result<(), AppError> {
        let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
        self.answer(number, &parts)
    }

    pub fn answer_with_pictures(&mut self, number: u32, files: &[Vec<u8>]) -> Result<(), AppError> {
        self.answer_with_small_pictures(number, files, usize::MAX)
    }

    pub(crate) fn answer_with_small_pictures(
        &mut self,
        number: u32,
        files: &[Vec<u8>],
        side: usize,
    ) -> Result<(), AppError> {
        let mut names = Vec::new();
        for file in files {
            let held: usize = self.given.values().sum();
            let limits = PictureLimits {
                work: ROOM_FOR_PICTURES.saturating_sub(held),
                pixels: MOST_PICTURE_PIXELS,
                side,
            };
            let Ok(picture) = Picture::decode_within(file, &limits) else {
                continue;
            };
            let Some(name) = self.keep_picture(picture)? else {
                break;
            };
            names.push(name);
        }
        let parts: Vec<&[u8]> = names.iter().map(String::as_bytes).collect();
        self.answer(number, &parts)
    }

    fn keep_picture(&mut self, picture: Picture) -> Result<Option<String>, AppError> {
        if self.given.len() >= MOST_GIVEN {
            return Ok(None);
        }
        self.gifts = self.gifts.wrapping_add(1);
        let name = format!("given picture {}", self.gifts);
        let bytes = picture.bytes();
        self.screen.add_picture(&name, picture);
        self.run("know", name.as_bytes())?;
        self.given.insert(name.clone(), bytes);
        Ok(Some(name))
    }

    fn render(&self, size: &str, view: &[u8]) -> Result<Option<Picture>, AppError> {
        let view = choscormobile_ui::decode(view)?;
        let size = size.split_once(' ').and_then(|(width, height)| {
            Some(Size {
                width: width.parse().ok()?,
                height: height.parse().ok()?,
            })
        });
        Ok(size.and_then(|size| self.screen.render(view, size)))
    }

    fn give_drawn(&mut self) -> Result<(), AppError> {
        for (number, picture) in core::mem::take(&mut self.drawn) {
            let name = match picture {
                Some(picture) => self.keep_picture(picture)?,
                None => None,
            };
            let mut answered = number.to_le_bytes().to_vec();
            if let Some(name) = name {
                answered.extend(u32::try_from(name.len()).unwrap_or(0).to_le_bytes());
                answered.extend(name.as_bytes());
            }
            self.run("answer", &answered)?;
        }
        Ok(())
    }

    pub fn type_key(&mut self, key: &KeyPress) -> Result<(), AppError> {
        if !self.screen.is_typing() {
            let name = match key {
                KeyPress::Text(text) if text == " " => "space",
                KeyPress::Text(text) => text,
                KeyPress::Delete => "delete",
                KeyPress::Return => "return",
                KeyPress::Left => "left",
                KeyPress::Right => "right",
            };
            return self.press(name);
        }
        let events = self.screen.type_key(key);
        self.deliver(&events)
    }

    pub fn press(&mut self, keys: &str) -> Result<(), AppError> {
        if matches!(keys, "tab" | "shift+tab") {
            let events = self.screen.step(keys == "tab");
            return self.deliver(&events);
        }
        if let Some(place) = self.screen.ringed()
            && let Some(key) = place.key
        {
            match keys {
                "return" | "space" => return self.activate(key),
                "left" | "right" if place.adjusts => return self.adjust(key, keys == "right"),
                _ => {}
            }
        }
        self.run("press", keys.as_bytes())?;
        self.settle()
    }

    pub fn catch_up_to(&mut self, clock: Clock, elapsed: u32) -> Result<(), AppError> {
        let passes = elapsed.min(LONGEST_CATCH_UP);
        if elapsed > passes {
            self.set_clock(Clock {
                milliseconds: clock.milliseconds.saturating_sub(u64::from(passes)),
                ..clock
            })?;
        }
        self.advance(passes)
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
        self.clock.milliseconds += u64::from(milliseconds);
        self.unseen = self.unseen.saturating_add(milliseconds);
        self.sleeps = self
            .sleeps
            .map(|sleeps| sleeps.saturating_sub(milliseconds));
        if self.follow_the_sun() {
            self.surround()?;
        }
        self.turn_widgets();
        self.end_cards()?;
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
            let others = [self.until_sun_moves(), self.until_widgets_turn()];
            self.sleeps
                .into_iter()
                .chain(others.into_iter().flatten())
                .min()
        }
    }

    pub fn take_damage(&mut self) -> PixelRect {
        self.screen.take_damage()
    }

    pub fn take_log(&mut self) -> String {
        let mut log = self.engine.take_log();
        log.push_str(&core::mem::take(&mut self.notes));
        log
    }

    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        self.screen.canvas()
    }

    pub fn let_go_of_unused_memory(&mut self) {
        self.engine.collect();
    }

    #[must_use]
    pub fn memory_used(&self) -> usize {
        self.engine.memory_used()
    }

    pub fn paste(&mut self, text: &str) -> Result<(), AppError> {
        let events = self.screen.paste(text);
        self.deliver(&events)
    }

    fn take_clips(&mut self) {
        for clip in self.screen.take_clips() {
            let (kind, text) = match clip {
                Clip::Copy(text) => ("copy", text),
                Clip::Paste => ("paste", String::new()),
            };
            if self.requests.len() < MOST_REQUESTS {
                self.requests.push(Request {
                    number: 0,
                    kind: kind.into(),
                    text,
                    data: Vec::new(),
                });
            }
        }
    }

    fn deliver(&mut self, events: &[Event]) -> Result<(), AppError> {
        self.take_clips();
        for event in events {
            self.receive(event)?;
        }
        self.settle()
    }

    fn settle(&mut self) -> Result<(), AppError> {
        for _ in 0..MOST_ROUNDS {
            for number in core::mem::take(&mut self.refused) {
                self.run("answer", &number.to_le_bytes())?;
            }
            self.give_drawn()?;
            let reports = self.screen.take_reports();
            if reports.is_empty() && self.refused.is_empty() && self.drawn.is_empty() {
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
        let (sleeps, rest) = answer
            .split_first_chunk()
            .ok_or(AppError::Screen(WireError::CutShort))?;
        let (changes, rest) = split_sized(rest).ok_or(AppError::Screen(WireError::CutShort))?;
        let (asked, frame) = split_sized(rest).ok_or(AppError::Screen(WireError::CutShort))?;
        self.keep(changes)?;
        self.note(asked)?;
        self.sleeps = Some(u32::from_le_bytes(*sleeps)).filter(|&sleeps| sleeps != u32::MAX);
        if !frame.is_empty() {
            self.screen.show(choscormobile_ui::decode(frame)?);
        }
        Ok(())
    }
}

fn read_request(bytes: &[u8]) -> Option<(Request, &[u8])> {
    let (number, rest) = bytes.split_first_chunk()?;
    let (kind, text, rest) = unpack(rest)?;
    let (data, rest) = split_sized(rest)?;
    let request = Request {
        number: u32::from_le_bytes(*number),
        kind,
        text: String::from_utf8_lossy(&text).into_owned(),
        data: data.to_vec(),
    };
    Some((request, rest))
}
