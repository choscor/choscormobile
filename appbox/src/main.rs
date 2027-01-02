#![no_std]
#![no_main]
#![expect(clippy::float_arithmetic)]

use choscormobile_app::{
    App, AppError, Clock, Contact, Extent, Fetches, Files, Hand, LONGEST_FILE_NAME, Package,
    Program, Request, Saved, Widget, pack, unpack_all,
};
use choscormobile_catalog::Live;
use choscormobile_ui::{Insets, PixelRect, Point, Screen, Size, Theme};
use choscormobile_user::clock::{VIETNAM_ZONE_MINUTES, ticks, ticks_per_second, ticks_to_ns};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, random_words, receive, receive_until, unix_time_ns};
use choscormobile_user::layout::{
    BOARD_BYTES, FACES_BYTES, FOR_HOME_BYTES, LIST_BYTES, LIVE_BYTES, MOST_PACKAGE_BYTES, PACKAGE,
    PAGE_SIZE, STORE_WINDOW,
};
use choscormobile_user::screen::{HEIGHT, Rectangle, SCALE_PERCENT, WIDTH};
use choscormobile_user::shared::Shared;
use choscormobile_user::shell::{
    ASK_TO_REMOVE, BAR, CANCEL_ALARM, CHANGE_PASSCODE, CHANGE_SETTINGS, CLOSE, DARK_BARS, DECLINE,
    DISMISS, Event, FILE, GIVEN, GIVES_FILE, GO_HOME, HIDE_LIVE, INSTALL, KEEP_PASSCODE,
    KEEPS_FILE, LAUNCH, LIVE, LOCK, LONGEST_PICKED, MAKE_ROOM, NO_APP, OPEN_WIDGET, PICK, PICKING,
    PLACE_WIDGET, REMOVE, SET_ALARM, SILENCE, STORE_CLOSED, STRIP, ShellService, TAKE_WIDGET,
    TAKEN, Ticket, WIDGETS, claim_store, read_about_apps, tell_about_widgets,
};
use choscormobile_user::store::{Answer, StoreService, WINDOW_BYTES};
use choscormobile_user::text::Console;
use choscormobile_user::touch::{Phase, TimedTouch};
use choscormobile_user::updates::{PIECE, Progress, Wish, ask_to_update};
use core::fmt::Write as _;
use core::mem::take;

extern crate alloc;

mod pages;
mod texts;
mod web;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::pages::Pages;
use crate::texts::TextService;
use crate::web::Web;

static SYSTEM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/system.pack"));

const CONSOLE: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const WAKES: Slot = Slot(2);
const KEEPER: Slot = Slot(3);
const LONGEST_WITHOUT_DRAWING: u64 = 50;
const HOME: u64 = 0;
const SAVED: &[u8] = b"saved";
const MOST_SAVED_BYTES: u64 = 4 << 20;
const MILLISECONDS_BEFORE_SAVING: u64 = 1000;
const MILLISECONDS_PER_FRAME: u32 = 16;
const LONGEST_SLEEP: u32 = 60_000;
const LONGEST_PAUSE: u32 = 3_600_000;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;

#[global_allocator]
static HEAP: Heap = Heap::making_room_with(close_another_app);

choscormobile_user::program!(main);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Activity {
    Active,
    Paused,
    Asleep,
}

struct Running {
    scale: f32,
    app: App,
    shell: ShellService,
    console: Console,
    hand: Hand,
    now: u64,
    activity: Activity,
    unanswered: Vec<u32>,
    picking: Option<Request>,
    is_picking: bool,
    about_files: Vec<Request>,
    about_texts: Vec<Request>,
    texts: Option<TextService>,
    fetches: Fetches,
    web: Web,
    pages: Pages,
    ticket: Option<Ticket>,
    new_widgets: [Option<Vec<u8>>; 2],
    opened_widget: Option<(u64, u64)>,
    store: Option<StoreService>,
    unsaved_since: Option<u64>,
    did_not_save: bool,
}

fn main(argument: u64) {
    let is_picking = argument & PICKING != 0;
    let argument = argument & !PICKING;
    let mut console = Console(CONSOLE);
    let shell = ShellService(SHELL);
    let (opened, saved, is_paused) = if argument == HOME {
        (Opened::default(), Saved::new(), false)
    } else {
        open_store(&shell, &mut console)
    };
    let problem = match open(argument, is_picking, saved) {
        Ok((app, scale)) => {
            let purpose = if is_picking { " to pick" } else { "" };
            let _ = writeln!(console, "app {argument} is open{purpose}");
            Running {
                scale,
                app,
                shell,
                console: Console(CONSOLE),
                hand: Hand::new(),
                now: milliseconds(),
                activity: if is_paused {
                    Activity::Paused
                } else {
                    Activity::Active
                },
                unanswered: Vec::new(),
                picking: None,
                is_picking,
                about_files: Vec::new(),
                about_texts: Vec::new(),
                texts: opened.texts.filter(|_| !is_picking),
                fetches: Fetches::default(),
                web: Web::new(opened.ticket, is_picking),
                pages: Pages::default(),
                ticket: opened.ticket,
                new_widgets: [None, None],
                opened_widget: opened.widget,
                store: opened.store,
                unsaved_since: None,
                did_not_save: false,
            }
            .run()
        }
        Err(problem) => problem,
    };
    let _ = writeln!(console, "app {argument} stopped: {problem}");
}

fn close_another_app() -> bool {
    ShellService(SHELL).ask(MAKE_ROOM, NO_APP)
}

#[derive(Default)]
struct Opened {
    store: Option<StoreService>,
    texts: Option<TextService>,
    ticket: Option<Ticket>,
    widget: Option<(u64, u64)>,
}

fn open_store(shell: &ShellService, console: &mut Console) -> (Opened, Saved, bool) {
    let mut is_paused = false;
    let mut widget = None;
    loop {
        match shell.next_event() {
            Some(Event::Widget { index, extent }) => widget = Some((index, extent)),
            Some(Event::Pause) => is_paused = true,
            Some(Event::Resume) => is_paused = false,
            Some(Event::Storage(ticket)) => {
                let Some(right) = claim_store(KEEPER, ticket) else {
                    continue;
                };
                let texts = TextService::claim(KEEPER, ticket.0);
                let mut store = StoreService::new(right, STORE_WINDOW);
                let saved = match read_saved(&mut store) {
                    Ok(saved) => saved,
                    Err(Answer::Damaged) => {
                        let _ = writeln!(console, "what the app saved is damaged");
                        Saved::new()
                    }
                    Err(_) => {
                        drop(store);
                        shell.ask(STORE_CLOSED, NO_APP);
                        continue;
                    }
                };
                let opened = Opened {
                    store: Some(store),
                    texts,
                    ticket: Some(ticket),
                    widget,
                };
                return (opened, saved, is_paused);
            }
            Some(_) => {}
            None => {
                receive(WAKES);
            }
        }
    }
}

fn read_saved(store: &mut StoreService) -> Result<Saved, Answer> {
    match read_whole(store, SAVED) {
        Ok(packed) => unpack_all(&packed).ok_or(Answer::Damaged),
        Err(Answer::NotFound) => Ok(Saved::new()),
        Err(problem) => Err(problem),
    }
}

fn read_whole(store: &mut StoreService, name: &[u8]) -> Result<Vec<u8>, Answer> {
    let mut contents = Vec::new();
    let mut part = vec![0; WINDOW_BYTES];
    loop {
        let (length, copied) = store.read(name, contents.len() as u64, &mut part)?;
        contents.extend_from_slice(&part[..copied]);
        if contents.len() as u64 >= length {
            return Ok(contents);
        }
        if copied == 0 || length > MOST_SAVED_BYTES {
            return Err(Answer::Damaged);
        }
    }
}

struct StoredFiles<'a> {
    store: &'a mut StoreService,
    console: &'a mut Console,
}

fn stored_name(name: &str) -> Vec<u8> {
    [FILE, name.as_bytes()].concat()
}

impl StoredFiles<'_> {
    fn is_done(&mut self, outcome: Result<(), Answer>) -> bool {
        if let Err(problem) = outcome {
            let _ = writeln!(self.console, "a file was not changed: {problem:?}");
        }
        outcome.is_ok()
    }
}

impl Files for StoredFiles<'_> {
    fn save(&mut self, name: &str, contents: &[u8]) -> bool {
        let outcome = self.store.save(&stored_name(name), contents);
        self.is_done(outcome)
    }

    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        read_whole(self.store, &stored_name(name)).ok()
    }

    fn delete(&mut self, name: &str) -> bool {
        let outcome = self.store.remove(&stored_name(name));
        self.is_done(outcome)
    }

    fn list(&mut self) -> Vec<(String, u64)> {
        let mut found = Vec::new();
        let mut name = [0; FILE.len() + LONGEST_FILE_NAME];
        for index in 0.. {
            let Ok((used, length)) = self.store.list(index, &mut name) else {
                break;
            };
            let name = name[..used].strip_prefix(FILE).map(<[u8]>::to_vec);
            if let Some(name) = name.and_then(|name| String::from_utf8(name).ok()) {
                found.push((name, length));
            }
        }
        found
    }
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

fn program(is_home: bool) -> Result<Program, AppError> {
    let mut packed = unpack_all(SYSTEM).unwrap_or_default();
    let mut part = |name: &str| packed.remove(name).ok_or(AppError::DamagedPackage);
    let system = |packed: &[u8]| Program::unpack(packed).ok_or(AppError::DamagedPackage);
    let mut program = system(&part("kit")?)?;
    if is_home {
        let home = system(&part("home")?)?;
        program.modules.extend(home.modules);
        program.pictures = home.pictures;
    } else {
        let package = Package::unpack(&handed_over(MOST_PACKAGE_BYTES));
        program.add(&package.ok_or(AppError::DamagedPackage)?)?;
    }
    Ok(program)
}

fn handed_over(most: usize) -> Vec<u8> {
    handed_over_at(0, most)
}

fn handed_over_at(offset: usize, most: usize) -> Vec<u8> {
    let mut length = [0; size_of::<u64>()];
    Shared::new(PACKAGE + offset, length.len()).load(&mut length);
    let length = usize::try_from(u64::from_le_bytes(length)).unwrap_or(0);
    let mut bytes = vec![0; length.min(most)];
    Shared::new(PACKAGE + offset + PAGE_SIZE, most).load(&mut bytes);
    bytes
}

fn open(argument: u64, is_picking: bool, saved: Saved) -> Result<(App, f32), AppError> {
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
    let mut program = program(is_home)?;
    program.seed = random_words().map_or(0, |[word, ..]| (word >> 32) as u32);
    program.clock = clock();
    program.saved = saved;
    program.preferences = ShellService(SHELL).settings();
    program.is_picking = is_picking;
    if is_picking {
        let mut name = Vec::new();
        ShellService(SHELL).read_offered(|part| name.extend_from_slice(part));
        program.offered = String::from_utf8(name).ok();
    }
    let mut screen = Screen::new(size, scale, Theme::Light);
    if is_home {
        screen.set_insets(Insets {
            top: points(BAR as u64, scale),
            bottom: points(STRIP as u64, scale),
            ..Insets::default()
        });
    }
    Ok((App::open(&program, screen)?, scale))
}

impl Running {
    fn is_paused(&self) -> bool {
        self.activity != Activity::Active
    }

    fn run(mut self) -> AppError {
        loop {
            if let Err(problem) = self.turn() {
                return problem;
            }
        }
    }

    fn turn(&mut self) -> Result<(), AppError> {
        let mut started = ticks();
        if !self.is_paused() {
            started = self.catch_up()?;
        }
        let draws_by = milliseconds() + LONGEST_WITHOUT_DRAWING;
        let mut has_more = true;
        while has_more && milliseconds() < draws_by {
            match self.shell.next_event() {
                Some(event) => self.feel(event)?,
                None => has_more = false,
            }
        }
        self.show();
        let log = self.app.take_log();
        let _ = self.console.write_str(&log);
        let mut has_answered = false;
        for request in self.app.take_requests() {
            if request.is_about_files() {
                self.about_files.push(request);
                continue;
            }
            if request.is_about_texts() && self.texts.is_some() {
                self.about_texts.push(request);
                continue;
            }
            if request.is_fetch() {
                self.fetches.add(&request, milliseconds());
                continue;
            }
            if request.is_about_pages() && self.ticket.is_some() {
                self.pages.add(request);
                continue;
            }
            if matches!(request.kind.as_str(), "widgets" | "live") {
                let are_live = request.kind == "live";
                self.new_widgets[usize::from(are_live)] =
                    (!self.is_picking).then_some(request.data);
                continue;
            }
            if request.is_about_settings() {
                self.use_settings(&request)?;
                has_answered = true;
                continue;
            }
            if let Some(picker) = request.picker()
                && self.ask_picker(picker, &request)
            {
                self.picking = Some(request);
                continue;
            }
            self.pass_on(&request);
            if request.number != 0 {
                self.unanswered.push(request.number);
            }
        }
        self.open_widget()?;
        self.hand_over_widgets(false);
        self.hand_over_widgets(true);
        let is_answered = self.pages.step(&mut self.app, self.ticket)?
            | self.use_files()?
            | self.use_texts()?
            | self.use_internet()?
            | has_answered;
        let saves_in = self.keep_saved();
        let waits = match self.app.next_change() {
            _ if has_more || is_answered => 0,
            _ if self.is_paused() => LONGEST_PAUSE,
            _ if !self.unanswered.is_empty() => MILLISECONDS_PER_FRAME,
            Some(0) => MILLISECONDS_PER_FRAME,
            Some(change) => change.min(LONGEST_SLEEP),
            None => LONGEST_SLEEP,
        };
        let waits = saves_in.map_or(waits, |saves| waits.min(saves));
        let fetches_in = self.fetches.next_change(milliseconds());
        let waits = fetches_in.map_or(waits, |change| waits.min(change));
        let wakes = started + u64::from(waits) * ticks_per_second() / 1000;
        if self.activity == Activity::Paused && waits == LONGEST_PAUSE {
            self.app.let_go_of_unused_memory();
            HEAP.give_back();
            self.activity = Activity::Asleep;
        }
        receive_until(WAKES, wakes);
        Ok(())
    }

    fn open_widget(&mut self) -> Result<(), AppError> {
        let Some(store) = self.store.as_mut() else {
            return Ok(());
        };
        let Some((index, extent)) = self.opened_widget.take() else {
            return Ok(());
        };
        let minute = self.app.minute();
        let link = read_whole(store, WIDGETS).ok().and_then(|bytes| {
            let mut widgets = Widget::read_all(&bytes)?.into_iter();
            let widget = widgets.nth(usize::try_from(index).ok()?)?;
            let mut faces = widget.faces.iter();
            let face = faces.find(|face| face.extent as u64 == extent)?;
            Some(face.at(minute)?.link.clone())
        });
        match link {
            Some(link) if !link.is_empty() => self.app.open_link(&link),
            _ => Ok(()),
        }
    }

    fn hand_over_widgets(&mut self, are_live: bool) {
        let (Some(store), Some(ticket)) = (self.store.as_mut(), self.ticket) else {
            return;
        };
        let waiting = &mut self.new_widgets[usize::from(are_live)];
        let Some(widgets) = waiting.take() else {
            return;
        };
        let name = if are_live { LIVE } else { WIDGETS };
        let is_known = read_whole(store, name).is_ok_and(|known| known == widgets);
        let saved = if is_known {
            Ok(())
        } else {
            store.save(name, &widgets)
        };
        match saved {
            Ok(()) => tell_about_widgets(KEEPER, ticket, are_live),
            Err(Answer::Locked | Answer::DiskFailed | Answer::NoReply) => {
                *waiting = Some(widgets);
                self.store = None;
                self.shell.ask(STORE_CLOSED, NO_APP);
            }
            Err(problem) => {
                let _ = writeln!(self.console, "the widgets were not saved: {problem:?}");
            }
        }
    }

    fn use_settings(&mut self, request: &Request) -> Result<(), AppError> {
        if request.kind == "settings apps" {
            let mut found = Vec::new();
            if let Some(ticket) = self.ticket {
                read_about_apps(KEEPER, ticket, |part| found.extend_from_slice(part));
            }
            let found = [found.as_slice()];
            let is_known = !found[0].is_empty();
            return self
                .app
                .answer(request.number, if is_known { &found } else { &[] });
        }
        if request.kind == "settings update" {
            let progress = self.update_system(request);
            let name = progress.map(Progress::name);
            let found = name.as_ref().map(|name| [name.as_bytes()]);
            return self.app.answer(
                request.number,
                found.as_ref().map_or(&[], |found| &found[..]),
            );
        }
        if request.kind == "settings internet" {
            let is_done = self.decide_to_connect(&request.text);
            return self
                .app
                .answer(request.number, if is_done { &[b"done"] } else { &[] });
        }
        if request.kind == "settings remove" {
            let app = request.text.parse().unwrap_or(NO_APP);
            let is_asked = self.shell.ask(ASK_TO_REMOVE, app);
            return self
                .app
                .answer(request.number, if is_asked { &[b"done"] } else { &[] });
        }
        let found = self.shell.settings();
        let found = match request.kind.as_str() {
            "settings read" => found,
            "settings change" => found
                .and_then(|found| request.changed(found))
                .filter(|wanted| self.shell.ask(CHANGE_SETTINGS, wanted.to_word())),
            _ => found.filter(|_| self.shell.ask(CHANGE_PASSCODE, NO_APP)),
        };
        self.app.answer_about_settings(request, found)
    }

    fn update_system(&mut self, request: &Request) -> Option<Progress> {
        let wish = Wish::from_name(&request.text)?;
        if wish == Wish::Add {
            self.store.as_mut()?.save(PIECE, &request.data).ok()?;
        }
        ask_to_update(KEEPER, self.ticket?, wish)
    }

    fn decide_to_connect(&self, text: &str) -> bool {
        let (app, is_allowed) = text.split_once(' ').unwrap_or_default();
        let app = app.parse().unwrap_or(NO_APP);
        self.shell.decide_to_connect(app, is_allowed == "1")
    }

    fn use_files(&mut self) -> Result<bool, AppError> {
        if self.about_files.is_empty() {
            return Ok(false);
        }
        let Some(store) = self.store.as_mut() else {
            return Ok(false);
        };
        if store.state().is_err() {
            self.store = None;
            self.shell.ask(STORE_CLOSED, NO_APP);
            return Ok(false);
        }
        let mut files = StoredFiles {
            store,
            console: &mut self.console,
        };
        for request in take(&mut self.about_files) {
            self.app
                .answer_about_files(&request, &mut files, !self.is_picking)?;
        }
        Ok(true)
    }

    fn use_texts(&mut self) -> Result<bool, AppError> {
        let mut is_answered = false;
        for request in take(&mut self.about_texts) {
            let may_keep = request.kind != "text keep" || self.save_now();
            let Some(texts) = self.texts.as_mut().filter(|_| may_keep) else {
                self.app.answer(request.number, &[])?;
                continue;
            };
            if request.waits_for_texts() && !take(&mut texts.has_changed) {
                self.about_texts.push(request);
                continue;
            }
            self.app.answer_about_texts(&request, texts)?;
            is_answered = true;
        }
        Ok(is_answered)
    }

    fn use_internet(&mut self) -> Result<bool, AppError> {
        let may_ask = !self.is_paused();
        let now = milliseconds();
        self.app
            .carry_on(&mut self.fetches, &mut self.web, now, may_ask)
    }

    fn save_now(&mut self) -> bool {
        if self.app.take_saved().is_some() {
            self.unsaved_since.get_or_insert(0);
        }
        if self.unsaved_since.is_some() {
            self.unsaved_since = Some(0);
            self.keep_saved();
        }
        self.unsaved_since.is_none() && !self.did_not_save
    }

    fn keep_saved(&mut self) -> Option<u32> {
        if self.is_picking {
            return None;
        }
        let now = milliseconds();
        if self.app.take_saved().is_some() {
            self.unsaved_since.get_or_insert(now);
        }
        let waited = now.saturating_sub(self.unsaved_since?);
        let is_paused = self.is_paused();
        let store = self.store.as_mut()?;
        if !is_paused && waited < MILLISECONDS_BEFORE_SAVING {
            return u32::try_from(MILLISECONDS_BEFORE_SAVING - waited).ok();
        }
        match store.save(SAVED, &pack(self.app.saved())) {
            Ok(()) => {
                self.unsaved_since = None;
                self.did_not_save = false;
            }
            Err(Answer::Locked | Answer::DiskFailed | Answer::NoReply) => {
                self.store = None;
                self.shell.ask(STORE_CLOSED, NO_APP);
            }
            Err(problem) => {
                self.unsaved_since = None;
                self.did_not_save = true;
                let _ = writeln!(self.console, "the app could not save: {problem:?}");
            }
        }
        None
    }

    fn ask_picker(&mut self, picker: u8, request: &Request) -> bool {
        if !request.is_saving() {
            return self.shell.ask(PICK, picker.into());
        }
        let store = self.store.as_mut().filter(|_| !self.is_picking);
        store.is_some_and(|store| store.save(GIVEN, &request.data).is_ok())
            && self.shell.offer(picker.into(), request.text.as_bytes())
    }

    fn give(&mut self, request: &Request) -> bool {
        let (Some(store), Ok(name)) = (&mut self.store, str::from_utf8(&request.data)) else {
            return false;
        };
        let outcome =
            read_whole(store, &stored_name(name)).and_then(|contents| store.save(GIVEN, &contents));
        outcome.is_ok()
    }

    fn take_given(&mut self) -> Option<Vec<u8>> {
        let store = self.store.as_mut()?;
        let given = read_whole(store, TAKEN).ok()?;
        store.remove(TAKEN).ok()?;
        Some(given)
    }

    fn pass_on(&mut self, request: &Request) {
        if request.kind == "unlock" {
            self.shell.unlock(request.text.as_bytes());
            return;
        }
        if request.kind == "let connect" {
            self.decide_to_connect(&request.text);
            return;
        }
        let about_widgets = match request.kind.as_str() {
            "place widget" => Some(PLACE_WIDGET),
            "take widget" => Some(TAKE_WIDGET),
            "open widget" => Some(OPEN_WIDGET),
            "hide live" => Some(HIDE_LIVE),
            _ => None,
        };
        if let Some(kind) = about_widgets {
            self.shell
                .ask_about_widget(kind, widget_words(&request.text));
            return;
        }
        if request.kind == "picked" {
            let picked = request.text.as_bytes();
            let fits = picked.len() <= LONGEST_PICKED;
            self.shell
                .finish_picking(if fits { picked } else { &[] }, 0);
            return;
        }
        if request.kind == "picked file" {
            let picked = request.text.as_bytes();
            let is_given = self.is_picking && picked.len() <= LONGEST_PICKED && self.give(request);
            self.shell
                .finish_picking(if is_given { picked } else { &[] }, GIVES_FILE);
            return;
        }
        if request.kind == "keep" {
            self.shell.finish_picking(b"kept", KEEPS_FILE);
            return;
        }
        let kind = match request.kind.as_str() {
            "launch" => LAUNCH,
            "close" => CLOSE,
            "home" => GO_HOME,
            "dismiss" => DISMISS,
            "lock" => LOCK,
            "keep passcode" => KEEP_PASSCODE,
            "install" => INSTALL,
            "decline" => DECLINE,
            "remove" => REMOVE,
            "silence" => SILENCE,
            "alarm" if request.text.is_empty() => CANCEL_ALARM,
            "alarm" => SET_ALARM,
            "dark bars" => DARK_BARS,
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
                self.activity = Activity::Paused;
                self.app.set_active(false)
            }
            Event::Resume => {
                if self.is_paused() {
                    self.activity = Activity::Active;
                    self.fetches.returned();
                    self.catch_up()?;
                }
                self.app.set_active(true)
            }
            Event::Storage(ticket) => {
                self.ticket = Some(ticket);
                self.web.ticket = Some(ticket);
                self.fetches.start_again();
                self.store =
                    claim_store(KEEPER, ticket).map(|right| StoreService::new(right, STORE_WINDOW));
                if let Some(texts) = TextService::claim(KEEPER, ticket.0) {
                    self.texts = Some(texts);
                }
                Ok(())
            }
            Event::Texts => {
                if let Some(texts) = &mut self.texts {
                    texts.has_changed = true;
                }
                Ok(())
            }
            Event::Widget { index, extent } => {
                self.opened_widget = Some((index, extent));
                Ok(())
            }
            Event::Settings(settings) => self.app.set_preferences(settings),
            Event::List => {
                let list = handed_over(LIST_BYTES - PAGE_SIZE);
                self.app.tell("apps", &String::from_utf8_lossy(&list))?;
                let board = handed_over_at(LIST_BYTES, BOARD_BYTES - PAGE_SIZE);
                let faces = handed_over_at(LIST_BYTES + BOARD_BYTES, FACES_BYTES - PAGE_SIZE);
                self.app.show_widgets(&faces);
                self.app.tell("widgets", &String::from_utf8_lossy(&board))?;
                let live = handed_over_at(FOR_HOME_BYTES - LIVE_BYTES, LIVE_BYTES - PAGE_SIZE);
                let live = Live::unpack(&live).unwrap_or_default();
                self.app.show_cards(live.cards())
            }
            Event::Picked => {
                let mut picked = Vec::new();
                self.shell
                    .read_picked(|part| picked.extend_from_slice(part));
                let picked = String::from_utf8(picked).unwrap_or_default();
                let Some(request) = self.picking.take() else {
                    return Ok(());
                };
                let has_file = request.kind != "pickContact" && !picked.is_empty();
                let file = if has_file { self.take_given() } else { None };
                self.app.answer_picking(&request, &picked, file)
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
        self.app.catch_up_to(clock(), elapsed)?;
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

fn widget_words(text: &str) -> [u64; 3] {
    let mut words = [NO_APP; 3];
    for (word, part) in words.iter_mut().zip(text.split(' ')) {
        let mut extents = Extent::HOME.iter();
        let extent = extents.find(|extent| extent.name() == part);
        *word = extent.map_or_else(|| part.parse().unwrap_or(NO_APP), |extent| *extent as u64);
    }
    words
}
