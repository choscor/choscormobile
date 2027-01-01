#![no_std]
#![no_main]
#![expect(clippy::float_arithmetic)]

use choscormobile_app::{App, AppError, Clock, Contact, Hand, Program, Request, unpack_all};
use choscormobile_ui::{Insets, PixelRect, Point, Screen, Size, Theme};
use choscormobile_user::clock::{ticks, ticks_per_second, ticks_to_ns};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, random_words, receive_until, unix_time_ns};
use choscormobile_user::screen::{HEIGHT, Rectangle, SCALE_PERCENT, WIDTH};
use choscormobile_user::shell::{
    BAR, CLOSE, DISMISS, Event, GO_HOME, LAUNCH, NO_APP, STRIP, ShellService,
};
use choscormobile_user::text::Console;
use choscormobile_user::touch::{Phase, TimedTouch};
use core::fmt::Write as _;
use core::mem::take;

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

static APPS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.pack"));

const CONSOLE: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const WAKES: Slot = Slot(2);
const HOME: u64 = 0;
const MILLISECONDS_PER_FRAME: u32 = 16;
const LONGEST_SLEEP: u32 = 60_000;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;
const VIETNAM_ZONE_MINUTES: i32 = 7 * 60;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

struct Running {
    scale: f32,
    app: App,
    shell: ShellService,
    console: Console,
    hand: Hand,
    now: u64,
    is_paused: bool,
    unanswered: Vec<u32>,
}

fn main(argument: u64) {
    let mut console = Console(CONSOLE);
    let problem = match open(argument) {
        Ok((app, scale)) => {
            let _ = writeln!(console, "app {argument} is open");
            Running {
                scale,
                app,
                shell: ShellService(SHELL),
                console: Console(CONSOLE),
                hand: Hand::new(),
                now: milliseconds(),
                is_paused: false,
                unanswered: Vec::new(),
            }
            .run()
        }
        Err(problem) => problem,
    };
    let _ = writeln!(console, "app {argument} stopped: {problem}");
}

fn milliseconds() -> u64 {
    ticks_to_ns(ticks()) / NANOSECONDS_PER_MILLISECOND
}

fn clock() -> Clock {
    Clock {
        milliseconds: unix_time_ns() / NANOSECONDS_PER_MILLISECOND,
        zone_minutes: VIETNAM_ZONE_MINUTES,
    }
}

fn points(pixels: u64, scale: f32) -> f32 {
    f32::from(u16::try_from(pixels).unwrap_or(u16::MAX)) / scale
}

fn program(argument: u64) -> Option<(Program, String)> {
    let mut packed = unpack_all(APPS)?;
    let mut program = Program::unpack(&packed.remove("kit")?)?;
    let name = match argument.checked_sub(1) {
        None => "home".into(),
        Some(app) => format!("{app}"),
    };
    let own = Program::unpack(&packed.remove(&name)?)?;
    program.modules.extend(own.modules);
    program.pictures = own.pictures;
    let list = String::from_utf8(packed.remove("list")?).ok()?;
    Some((program, list))
}

fn open(argument: u64) -> Result<(App, f32), AppError> {
    let is_home = argument == HOME;
    let scale = points(SCALE_PERCENT, 100.0);
    let height = if is_home {
        HEIGHT
    } else {
        HEIGHT - BAR - STRIP
    };
    let size = Size {
        width: points(WIDTH as u64, scale),
        height: points(height as u64, scale),
    };
    let (mut program, list) = program(argument).unwrap_or_default();
    program.seed = random_words().map_or(0, |[word, ..]| (word >> 32) as u32);
    program.clock = clock();
    let mut screen = Screen::new(size, scale, Theme::Light);
    if is_home {
        screen.set_insets(Insets {
            top: points(BAR as u64, scale),
            bottom: points(STRIP as u64, scale),
            ..Insets::default()
        });
    }
    let mut app = App::open(&program, screen)?;
    if is_home {
        app.tell("apps", &list)?;
    }
    Ok((app, scale))
}

impl Running {
    fn run(mut self) -> AppError {
        loop {
            if let Err(problem) = self.turn() {
                return problem;
            }
        }
    }

    fn turn(&mut self) -> Result<(), AppError> {
        let mut started = ticks();
        if !self.is_paused {
            started = self.catch_up()?;
        }
        while let Some(event) = self.shell.next_event() {
            self.feel(event)?;
        }
        self.show();
        let log = self.app.take_log();
        let _ = self.console.write_str(&log);
        for request in self.app.take_requests() {
            self.pass_on(&request);
            if request.number != 0 {
                self.unanswered.push(request.number);
            }
        }
        let waits = match self.app.next_change() {
            _ if self.is_paused => LONGEST_SLEEP,
            _ if !self.unanswered.is_empty() => MILLISECONDS_PER_FRAME,
            Some(0) => MILLISECONDS_PER_FRAME,
            Some(change) => change.min(LONGEST_SLEEP),
            None => LONGEST_SLEEP,
        };
        let wakes = started + u64::from(waits) * ticks_per_second() / 1000;
        receive_until(WAKES, wakes);
        Ok(())
    }

    fn pass_on(&mut self, request: &Request) {
        let kind = match request.kind.as_str() {
            "launch" => LAUNCH,
            "close" => CLOSE,
            "home" => GO_HOME,
            "dismiss" => DISMISS,
            _ => return,
        };
        let app = request.text.parse().unwrap_or(NO_APP);
        if !self.shell.ask(kind, app) {
            let _ = writeln!(self.console, "the shell refused {}", request.kind);
        }
    }

    fn feel(&mut self, event: Event) -> Result<(), AppError> {
        match event {
            Event::Touch(touch) => self.touch(touch),
            Event::Pause => {
                self.is_paused = true;
                self.app.set_active(false)
            }
            Event::Resume => {
                if self.is_paused {
                    self.is_paused = false;
                    self.catch_up()?;
                }
                self.app.set_active(true)
            }
            Event::Place => {
                let mut bytes = Vec::new();
                self.shell.read_place(|part| bytes.extend_from_slice(part));
                self.app.tell("place", &String::from_utf8_lossy(&bytes))
            }
        }
    }

    fn catch_up(&mut self) -> Result<u64, AppError> {
        let now = milliseconds();
        let elapsed = now.saturating_sub(self.now);
        self.now = now;
        let elapsed = u32::try_from(elapsed).unwrap_or(u32::MAX);
        self.app.advance(elapsed.min(LONGEST_SLEEP * 2))?;
        if elapsed > LONGEST_SLEEP * 2 {
            self.app.set_clock(clock())?;
        }
        for number in take(&mut self.unanswered) {
            self.app.answer(number, &[])?;
        }
        Ok(ticks())
    }

    fn touch(&mut self, timed: TimedTouch) -> Result<(), AppError> {
        let touch = timed.touch;
        let scale = self.scale;
        let at = Point {
            x: points(touch.x.into(), scale),
            y: points(touch.y.into(), scale),
        };
        let contact = match touch.phase {
            Phase::Down => Contact::Down,
            Phase::Move => Contact::Move,
            Phase::Up => Contact::Up,
            Phase::Cancel => Contact::Cancel,
        };
        self.hand
            .feel(touch.finger, contact, at)
            .map_or(Ok(()), |touch| self.app.touch(touch))
    }

    fn show(&mut self) {
        let Some(area) = visible(self.app.take_damage()) else {
            return;
        };
        let canvas = self.app.canvas();
        let width = usize::try_from(canvas.bounds().width()).unwrap_or(0);
        let rows = canvas.pixels().chunks_exact(width.max(1));
        for (row, pixels) in rows.enumerate().take(area.bottom).skip(area.top) {
            let columns = pixels.iter().enumerate();
            for (column, color) in columns.take(area.right).skip(area.left) {
                self.shell.draw(column, row, *color);
            }
        }
        self.shell.drew(area);
    }
}

fn visible(damage: PixelRect) -> Option<Rectangle> {
    let side = |place: i32, most: usize| usize::try_from(place).unwrap_or(0).min(most);
    let Rectangle { right, bottom, .. } = Rectangle::WHOLE;
    let area = Rectangle {
        left: side(damage.left, right),
        top: side(damage.top, bottom),
        right: side(damage.right, right),
        bottom: side(damage.bottom, bottom),
    };
    (area.left < area.right && area.top < area.bottom).then_some(area)
}
