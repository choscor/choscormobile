#![no_std]
#![no_main]
#![expect(clippy::float_arithmetic)]

use choscormobile_app::{App, AppError, Contact, Hand, Program};
use choscormobile_ui::{PixelRect, Point, Screen as Drawn, Size, Theme};
use choscormobile_user::clock::{ticks, ticks_per_second, ticks_to_ns};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, random_words, receive_until};
use choscormobile_user::screen::{Rectangle, Screen};
use choscormobile_user::text::Console;
use choscormobile_user::touch::{Phase, TimedTouch, TouchService};
use core::fmt::Write as _;

static APP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.pack"));

const CONSOLE: Slot = Slot(0);
const DISPLAY: Slot = Slot(1);
const TOUCH: Slot = Slot(2);
const WAKES: Slot = Slot(3);
const MILLISECONDS_PER_FRAME: u32 = 16;
const LONGEST_SLEEP: u32 = 60_000;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

struct Running {
    scale: f32,
    app: App,
    screen: Screen,
    touches: TouchService,
    console: Console,
    hand: Hand,
    now: u64,
}

fn main(_: u64) {
    let mut console = Console(CONSOLE);
    let problem = match open() {
        Ok((app, scale)) => Running {
            scale,
            app,
            screen: Screen(DISPLAY),
            touches: TouchService(TOUCH),
            console: Console(CONSOLE),
            hand: Hand::new(),
            now: milliseconds(),
        }
        .run(),
        Err(problem) => problem,
    };
    let _ = writeln!(console, "the app stopped: {problem}");
}

fn milliseconds() -> u64 {
    ticks_to_ns(ticks()) / NANOSECONDS_PER_MILLISECOND
}

fn points(pixels: u64, scale: f32) -> f32 {
    f32::from(u16::try_from(pixels).unwrap_or(u16::MAX)) / scale
}

fn open() -> Result<(App, f32), AppError> {
    let (width, height, percent) = Screen(DISPLAY).size_and_scale();
    let scale = points(percent, 100.0);
    let size = Size {
        width: points(width, scale),
        height: points(height, scale),
    };
    let mut program = Program::unpack(APP).unwrap_or_default();
    program.seed = random_words().map_or(0, |[word, ..]| (word >> 32) as u32);
    let app = App::open(&program, Drawn::new(size, scale, Theme::Light))?;
    Ok((app, scale))
}

impl Running {
    fn run(mut self) -> AppError {
        let _ = writeln!(self.console, "the app is open");
        loop {
            if let Err(problem) = self.turn() {
                return problem;
            }
        }
    }

    fn turn(&mut self) -> Result<(), AppError> {
        let started = self.catch_up()?;
        while let Some(touch) = self.touches.next_touch() {
            self.feel(touch)?;
        }
        self.show();
        let log = self.app.take_log();
        let _ = self.console.write_str(&log);
        let waits = match self.app.next_change() {
            Some(0) => MILLISECONDS_PER_FRAME,
            Some(change) => change.min(LONGEST_SLEEP),
            None => LONGEST_SLEEP,
        };
        let wakes = started + u64::from(waits) * ticks_per_second() / 1000;
        receive_until(WAKES, wakes);
        Ok(())
    }

    fn catch_up(&mut self) -> Result<u64, AppError> {
        let now = milliseconds();
        let elapsed = now.saturating_sub(self.now);
        self.now = now;
        self.app
            .advance(u32::try_from(elapsed).unwrap_or(u32::MAX))?;
        Ok(ticks())
    }

    fn feel(&mut self, timed: TimedTouch) -> Result<(), AppError> {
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
                self.screen.draw(column, row, *color);
            }
        }
        self.screen.show(area);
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
