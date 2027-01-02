use core::mem::take;
use std::collections::{BTreeMap, VecDeque};
use std::env;
use std::fmt::{Arguments, Write as _};
use std::io;
use std::net::Ipv4Addr;

use choscormobile_catalog::{
    Board, Catalog, Connections, Live, Offer, Refusal, describe_addresses, describe_system,
    free_file_name,
};
use choscormobile_package::Signed;
use choscormobile_shell::{
    Alarms, AppId, Area, Attempt, CONTACTS, Colors, Edges, Effect, FILES, Guard, MESSAGES,
    NewTexts, Outcome, PHOTOS, Phase, Preferences, Report, Request, SETTINGS, Shell, Slot, Surface,
    Touch as FingerTouch, is_passcode,
};
use choscormobile_ui::{
    Canvas, Insets, KeyPress, Language, PixelRect, Point, Screen, Size, Theme, Touch,
};
use choscormobile_webdesk::{Desk, Moment, Order, answer_at_home};

use crate::app::{
    App, AppError, Bundle, Clock, Extent, Fetches, HOME_KIT, KIT, Package, Program,
    Request as Asked, Widget, build,
};
use crate::device::Device;
use crate::internet::{ForApp, SimulatedInternet};
use crate::texts::SimulatedTexts;

pub const SLOTS: usize = 6;
const ALARMS: usize = 16;
const BAR: f32 = 32.0;
const STRIP: f32 = 24.0;
const DISK_BYTES: u64 = 64 << 20;
const SYSTEM_BUILD: u32 = 1;
const ADDRESS: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 15);
const PICKERS: [AppId; 3] = [CONTACTS, PHOTOS, FILES];

#[derive(Clone, Copy)]
pub struct Look {
    pub size: Size,
    pub scale: f32,
    pub theme: Theme,
    pub language: Language,
}

impl Look {
    fn preferences(self) -> Preferences {
        let mut preferences = Preferences::NEW;
        preferences.speaks_vietnamese = self.language == Language::Vietnamese;
        if self.theme == Theme::Dark {
            preferences.colors = Colors::Dark;
        }
        preferences
    }
}

pub struct Phone {
    shell: Shell<SLOTS>,
    look: Look,
    preferences: Preferences,
    catalog: Catalog,
    board: Board,
    shows_board: bool,
    live: Live,
    widgets: BTreeMap<u32, Vec<u8>>,
    programs: BTreeMap<u32, Program>,
    files: BTreeMap<u32, BTreeMap<String, Vec<u8>>>,
    delivered: Option<(Program, Offer)>,
    home_program: Program,
    home: Option<Host>,
    slots: [Option<Box<Host>>; SLOTS],
    fingers: [Option<Point>; 2],
    clock: Clock,
    clipboard: String,
    picked: (String, Option<Vec<u8>>),
    guard: Guard,
    alarms: Alarms<ALARMS>,
    new_texts: NewTexts,
    texts: SimulatedTexts,
    connections: Connections,
    pub internet: SimulatedInternet,
    pub fresh_desks: usize,
    passcode: Option<String>,
    canvas: Canvas,
    damage: Area,
    log: String,
}

struct Host {
    app: App,
    hand: Hand,
    idle: u32,
    unanswered: Vec<u32>,
    picking: Option<Asked>,
    about_texts: Option<Asked>,
    fetches: Fetches,
    desk: Option<Desk>,
    loses_order: bool,
    has_new_texts: bool,
}

#[derive(Clone, Copy, Default)]
struct Hand {
    first: Option<u8>,
    second: Option<u8>,
}

impl Hand {
    fn follow(&mut self, touch: FingerTouch, place: Point) -> Option<Touch> {
        let finger = Some(touch.finger);
        match touch.phase {
            Phase::Down if self.first.is_none() => {
                self.first = finger;
                Some(Touch::Down(place))
            }
            Phase::Down if self.second.is_none() => {
                self.second = finger;
                Some(Touch::Second(place))
            }
            Phase::Move if self.first == finger => Some(Touch::Move(place)),
            Phase::Move if self.second == finger => Some(Touch::Second(place)),
            Phase::Up if self.first == finger => {
                *self = Self::default();
                Some(Touch::Up(place))
            }
            Phase::Cancel if self.first == finger => {
                *self = Self::default();
                Some(Touch::Cancel)
            }
            Phase::Up | Phase::Cancel if self.second == finger => {
                self.second = None;
                Some(Touch::SecondUp)
            }
            _ => None,
        }
    }
}

impl Phone {
    pub fn start(
        home: &Bundle,
        built_in: &[Bundle],
        look: Look,
        clock: Clock,
    ) -> Result<Self, AppError> {
        let Size { width, height } = look.size;
        let canvas = Canvas::new(pixels(width, look.scale), pixels(height, look.scale));
        let edges = Edges::new(
            canvas.bounds().width(),
            canvas.bounds().height(),
            pixels(BAR, look.scale),
            pixels(STRIP, look.scale),
        );
        let kit: Vec<_> = [HOME_KIT].into_iter().chain(KIT).collect();
        let about = built_in.iter().filter_map(|app| app.about.as_ref());
        let catalog = Catalog::new(about.map(Into::into).collect());
        let programs = (0..)
            .zip(built_in)
            .map(|(number, app)| Ok((number, build(app, &KIT)?)))
            .collect::<Result<_, AppError>>()?;
        let mut phone = Self {
            shell: Shell::new(edges),
            look,
            preferences: look.preferences(),
            catalog,
            board: Board::default(),
            shows_board: true,
            live: Live::default(),
            widgets: BTreeMap::new(),
            programs,
            files: BTreeMap::new(),
            delivered: None,
            home_program: build(home, &kit)?,
            home: None,
            slots: [const { None }; SLOTS],
            fingers: [None; 2],
            clock,
            clipboard: String::new(),
            picked: Default::default(),
            guard: Guard::WITHOUT_LOCK,
            alarms: Alarms::NONE,
            new_texts: NewTexts::NONE,
            texts: SimulatedTexts::new(clock.milliseconds),
            connections: Connections::default(),
            internet: SimulatedInternet::at(ADDRESS),
            fresh_desks: 0,
            passcode: None,
            canvas,
            damage: edges.screen,
            log: String::new(),
        };
        phone.home = Some(phone.open_home()?);
        phone.carry_out(vec![Effect::Report]);
        Ok(phone)
    }

    pub fn use_passcode(&mut self) {
        self.guard = Guard::NEW;
        self.guard.learn(Outcome::Missing);
        let mut effects = Vec::new();
        self.shell.lock(|effect| effects.push(effect));
        self.carry_out(effects);
    }

    #[must_use]
    pub const fn shell(&self) -> &Shell<SLOTS> {
        &self.shell
    }

    #[must_use]
    pub fn app(&self, surface: Surface) -> Option<&App> {
        let host = match surface {
            Surface::Home => self.home.as_ref(),
            Surface::App(slot) => self.slots.get(usize::from(slot.0))?.as_deref(),
        };
        host.map(|host| &host.app)
    }

    pub fn take_log(&mut self) -> String {
        take(&mut self.log)
    }

    fn note(&mut self, line: Arguments<'_>) {
        let _ = writeln!(self.log, "{line}");
    }

    fn open_home(&self) -> Result<Host, AppError> {
        let Look { size, scale, .. } = self.look;
        let mut program = self.home_program.clone();
        program.clock = self.clock;
        program.preferences = Some(self.preferences);
        let mut screen = Screen::new(size, scale, Theme::Light);
        screen.set_insets(Insets {
            top: BAR,
            bottom: STRIP,
            ..Insets::default()
        });
        let mut app = App::open(&program, screen)?;
        app.tell("apps", &self.list())?;
        self.show_board_on(&mut app)?;
        Ok(Host::new(app))
    }

    pub fn deliver(&mut self, file: &[u8]) -> Result<(), AppError> {
        let mut program = Program::system(&KIT)?;
        let mut offer = Offer::read(file);
        if let Ok(signed) = Signed::open(file)
            && let Some(package) = Package::unpack(signed.contents)
        {
            program.add(&package)?;
        } else {
            offer.refusal.get_or_insert(Refusal::Damaged);
        }
        offer.compare(&self.catalog);
        self.delivered = Some((program, offer));
        self.show_apps();
        Ok(())
    }

    fn list(&self) -> String {
        let offer = self.delivered.as_ref().map(|(_, offer)| offer);
        self.catalog.describe(offer)
    }

    fn show_apps(&mut self) {
        let list = self.list();
        let effects = self.ask(Surface::Home, |host| host.app.tell("apps", &list));
        self.carry_out(effects);
    }

    fn show_board_on(&self, home: &mut App) -> Result<(), AppError> {
        home.show_cards(self.live.cards())?;
        if self.shell.is_locked() {
            home.show_widgets(&[]);
            return home.tell("widgets", "");
        }
        let load = |app| Widget::read_all(self.widgets.get(&app)?);
        home.show_widgets(&self.board.faces(load));
        home.tell("widgets", &self.board.describe())
    }

    fn show_board(&mut self) -> Vec<Effect> {
        let Some(mut host) = self.home.take() else {
            return Vec::new();
        };
        let outcome = self.show_board_on(&mut host.app);
        self.home = Some(host);
        self.settle(Surface::Home, outcome)
    }

    fn learn_widgets(&mut self, surface: Surface, widgets: &[u8], are_live: bool) -> Vec<Effect> {
        let Surface::App(slot) = surface else {
            return Vec::new();
        };
        let app = self.shell.app_in(slot);
        let Some(app) = app.filter(|_| self.shell.picks_for(slot).is_none()) else {
            return Vec::new();
        };
        if are_live {
            return if self.live.show(app.0, widgets) {
                self.show_board()
            } else {
                Vec::new()
            };
        }
        let read = Widget::read_all(widgets).unwrap_or_default();
        self.widgets.insert(app.0, widgets.to_vec());
        if self.board.learn(app.0, &read) | self.board.shows(app.0) {
            self.show_board()
        } else {
            Vec::new()
        }
    }

    fn change_board(&mut self, kind: &str, text: &str) -> Vec<Effect> {
        if kind == "take widget" {
            self.board.take_away(text.parse().unwrap_or(0));
            return self.show_board();
        }
        if kind == "hide live" {
            self.live.forget(text.parse().unwrap_or(u32::MAX));
            return self.show_board();
        }
        let Some((app, index, extent)) = read_widget(text) else {
            return Vec::new();
        };
        if kind == "place widget" {
            self.board.place(app, index, extent);
            return self.show_board();
        }
        let minute = u32::try_from(self.clock.milliseconds / 60_000).unwrap_or(u32::MAX);
        let link = self.widgets.get(&app).and_then(|widgets| {
            let widget = Widget::read_all(widgets)?.into_iter().nth(index)?;
            let face = widget
                .faces
                .into_iter()
                .find(|face| face.extent == extent)?;
            Some(face.at(minute)?.link.clone())
        });
        let started = self.respond(Surface::Home, "launch", &app.to_string());
        self.carry_out(started);
        if let Surface::App(slot) = self.shell.in_front()
            && self.shell.app_in(slot) == Some(AppId(app))
            && let Some(link) = link.filter(|link| !link.is_empty())
        {
            return self.ask(Surface::App(slot), |host| host.app.open_link(&link));
        }
        Vec::new()
    }

    fn change_apps(&mut self, kind: &str, app: Option<AppId>) -> Vec<Effect> {
        let mut effects = Vec::new();
        match (kind, app) {
            ("install", _) => {
                if let Some((mut program, offer)) = self.delivered.take()
                    && let Ok(placed) = self.catalog.install(offer.app)
                {
                    let close = Request::Close(AppId(placed.number));
                    self.shell
                        .request(Surface::Home, close, |effect| effects.push(effect));
                    if let Some(before) = self.programs.remove(&placed.number) {
                        program.saved = before.saved;
                    }
                    self.programs.insert(placed.number, program);
                }
            }
            ("decline", _) => self.delivered = None,
            (_, Some(app)) => {
                let close = Request::Close(app);
                self.shell
                    .request(Surface::Home, close, |effect| effects.push(effect));
                if self.catalog.remove(app.0) {
                    self.programs.remove(&app.0);
                    self.files.remove(&app.0);
                    self.connections.forget(app.0);
                    self.alarms.forget(app);
                    self.widgets.remove(&app.0);
                    self.board.forget(app.0);
                    self.live.forget(app.0);
                    effects.extend(self.show_board());
                }
            }
            _ => {}
        }
        self.show_apps();
        effects
    }

    fn open_app(&self, id: AppId, asker: Option<Slot>) -> Result<Host, AppError> {
        let Look { size, scale, .. } = self.look;
        let size = Size {
            width: size.width,
            height: size.height - BAR - STRIP,
        };
        let mut program = self.programs.get(&id.0).cloned().unwrap_or_default();
        program.clock = self.clock;
        program.is_picking = asker.is_some();
        let offer = asker.and_then(|asker| self.offer_of(asker));
        program.offered = offer.map(|offer| offer.text.clone());
        program.preferences = Some(self.preferences);
        let screen = Screen::new(size, scale, Theme::Light);
        Ok(Host::new(App::open(&program, screen)?))
    }

    fn host(&mut self, surface: Surface) -> Option<&mut Host> {
        match surface {
            Surface::Home => self.home.as_mut(),
            Surface::App(slot) => self.slots.get_mut(usize::from(slot.0))?.as_deref_mut(),
        }
    }

    fn ask(
        &mut self,
        surface: Surface,
        work: impl FnOnce(&mut Host) -> Result<(), AppError>,
    ) -> Vec<Effect> {
        let Some(host) = self.host(surface) else {
            return Vec::new();
        };
        let outcome = work(host);
        self.settle(surface, outcome)
    }

    fn settle(&mut self, surface: Surface, outcome: Result<(), AppError>) -> Vec<Effect> {
        let mut effects = Vec::new();
        if let Err(error) = outcome {
            self.note(format_args!("{surface:?} stopped: {error}"));
            match surface {
                Surface::Home => self.home = None,
                Surface::App(slot) => self.slots[usize::from(slot.0)] = None,
            }
            self.shell.stopped(surface, |effect| effects.push(effect));
            return effects;
        }
        self.shell.answered(surface);
        let Some(host) = self.host(surface) else {
            return effects;
        };
        let (log, requests, damage) = (
            host.app.take_log(),
            host.app.take_requests(),
            host.app.take_damage(),
        );
        let numbers = requests.iter().map(|request| request.number);
        host.unanswered
            .extend(numbers.filter(|&number| number != 0));
        let saved = host.app.take_saved().cloned();
        self.log.push_str(&log);
        if let (Surface::App(slot), Some(saved)) = (surface, saved)
            && self.shell.picks_for(slot).is_none()
            && let Some(id) = self.shell.app_in(slot)
            && let Some(program) = self.programs.get_mut(&id.0)
        {
            program.saved = saved;
        }
        if !damage.is_empty() {
            let changed = Area {
                left: damage.left,
                top: damage.top,
                right: damage.right,
                bottom: damage.bottom,
            };
            self.shell
                .drew(surface, changed, |effect| effects.push(effect));
        }
        for request in requests {
            let more = match request.kind.as_str() {
                _ if request.is_about_files() => self.use_files(surface, &request),
                _ if request.is_about_pages() => self.use_pages(surface, &request),
                _ if request.is_about_texts() => self.use_texts(surface, &request),
                _ if request.is_fetch() => self.fetch(surface, &request),
                "widgets" | "live" => {
                    self.learn_widgets(surface, &request.data, request.kind == "live")
                }
                _ if request.is_about_settings() => self.use_settings(surface, &request),
                _ if request.picker().is_some() => self.pick(surface, request),
                "picked" | "picked file" | "keep" => self.finish_picking(surface, &request),
                kind => self.respond(surface, kind, &request.text),
            };
            effects.extend(more);
        }
        effects
    }

    fn respond(&mut self, surface: Surface, kind: &str, text: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        let app = text.parse().map(AppId).ok();
        let is_installed = app.is_some_and(|app| self.programs.contains_key(&app.0));
        let wanted = match kind {
            "launch" if is_installed => app.map(Request::Open),
            "close" => app.map(Request::Close),
            "home" => Some(Request::GoHome),
            "dismiss" => Some(Request::Dismiss),
            "dark bars" => Some(Request::DarkBars(text == "1")),
            _ => None,
        };
        if let Some(wanted) = wanted {
            let is_allowed = self
                .shell
                .request(surface, wanted, |effect| effects.push(effect));
            if !is_allowed {
                self.note(format_args!("{surface:?} may not ask for {wanted:?}"));
            }
        } else if kind == "let connect" {
            self.decide_to_connect(surface, text, |effect| effects.push(effect));
        } else if kind == "alarm" {
            if !self.alarms.set(&self.shell, surface, text.parse().ok()) {
                self.note(format_args!("{surface:?} may not set an alarm now"));
            }
        } else if kind == "silence" && surface == Surface::Home {
            if let Some(app) = app {
                self.alarms.silence(app);
            }
            effects.push(Effect::Report);
        } else if matches!(kind, "install" | "decline" | "remove")
            && surface == Surface::Home
            && self.shell.in_front() == surface
            && !self.shell.is_locked()
        {
            effects = self.change_apps(kind, app);
        } else if matches!(
            kind,
            "place widget" | "take widget" | "open widget" | "hide live"
        ) && surface == Surface::Home
            && self.shell.in_front() == surface
            && !self.shell.is_locked()
        {
            effects = self.change_board(kind, text);
        } else if surface == Surface::Home && matches!(kind, "lock" | "unlock" | "keep passcode") {
            let push = |effect| effects.push(effect);
            if kind == "lock" {
                if self.guard.close() {
                    self.shell.lock(push);
                }
            } else {
                if kind == "unlock" {
                    self.try_passcode(text);
                } else {
                    self.guard.keep_passcode();
                }
                if self.guard.is_open() {
                    self.shell.unlock(push);
                    if let Some(slot) = self.shell.returns_to() {
                        let is_quiet = self.alarms.ringing().next().is_none();
                        let push = |effect| effects.push(effect);
                        self.shell.go_back(slot, is_quiet, push);
                    }
                } else {
                    effects.push(Effect::Report);
                }
            }
        } else if self.shell.in_front() != surface {
            self.note(format_args!("{surface:?} may not ask for {kind} now"));
        } else if kind == "copy" {
            text.clone_into(&mut self.clipboard);
        } else if kind == "paste" {
            let copied = self.clipboard.clone();
            effects = self.ask(surface, |host| host.app.paste(&copied));
        } else {
            self.note(format_args!("The app asks: {kind} {text}"));
        }
        effects
    }

    fn describe_space(&self) -> String {
        let used = |app| {
            let files = self.files.get(&app).into_iter().flatten();
            let files: u64 = files.map(|(_, file)| file.len() as u64).sum();
            let package = self
                .programs
                .get(&app)
                .filter(|_| self.catalog.is_installed(app));
            files + package.map_or(0, |program| program.pack().len() as u64)
        };
        let all: u64 = self.catalog.apps().map(|(app, _)| used(app)).sum();
        let SimulatedInternet { v4, v6, .. } = self.internet;
        let about = self.catalog.describe_space(
            (DISK_BYTES.saturating_sub(all), DISK_BYTES),
            used,
            &self.connections,
        );
        let updates = env::var("CHOSCORMOBILE_UPDATES").ok();
        about + &describe_addresses(v4, v6) + &describe_system(SYSTEM_BUILD, updates.as_deref())
    }

    fn use_settings(&mut self, surface: Surface, request: &Asked) -> Vec<Effect> {
        let mut effects = Vec::new();
        let may_change = self.shell.may_change_settings(surface);
        let before = self.preferences;
        let found = match request.kind.as_str() {
            "settings read" => Some(before),
            "settings change" => request.changed(before).filter(|_| may_change),
            "settings passcode" => (may_change && self.guard.renew()).then_some(before),
            _ => None,
        };
        let is_settings =
            matches!(surface, Surface::App(slot) if self.shell.app_in(slot) == Some(SETTINGS));
        let space = match request.kind.as_str() {
            "settings apps" => Some(is_settings.then(|| self.describe_space())),
            "settings internet" => {
                let push = |effect| effects.push(effect);
                let is_done = self.decide_to_connect(surface, &request.text, push);
                Some(is_done.then(String::new))
            }
            "settings remove" => {
                let app = request.text.parse().unwrap_or(u32::MAX);
                let wanted = Request::AskToRemove(AppId(app));
                let is_asked = self
                    .shell
                    .request(surface, wanted, |effect| effects.push(effect));
                Some(is_asked.then(String::new))
            }
            _ => None,
        };
        if let Some(space) = space {
            if let Some(host) = self.host(surface) {
                host.unanswered.retain(|waiting| *waiting != request.number);
            }
            effects.extend(self.ask(surface, |host| {
                let parts = space.as_ref().map(|space| [space.as_bytes()]);
                host.app.answer(
                    request.number,
                    parts.as_ref().map_or(&[], |parts| &parts[..]),
                )
            }));
            return effects;
        }
        if request.kind == "settings passcode" && found.is_some() {
            self.shell.lock(|effect| effects.push(effect));
        }
        if let Some(host) = self.host(surface) {
            host.unanswered.retain(|waiting| *waiting != request.number);
        }
        if let Some(changed) = found.filter(|found| *found != before) {
            self.preferences = changed;
            let apps = (0..).map(Slot).take(SLOTS).map(Surface::App);
            for surface in apps.chain([Surface::Home]) {
                effects.extend(self.ask(surface, |host| host.app.set_preferences(changed)));
            }
        }
        effects.extend(self.ask(surface, |host| {
            host.app.answer_about_settings(request, found)
        }));
        effects
    }

    fn decide_to_connect(
        &mut self,
        surface: Surface,
        text: &str,
        effect: impl FnMut(Effect),
    ) -> bool {
        let (app, is_allowed) = text.split_once(' ').unwrap_or_default();
        let Some(app) = app.parse().ok().map(AppId) else {
            return false;
        };
        let may_decide = self.shell.may_decide(surface, app);
        if may_decide {
            self.connections.decide(app.0, is_allowed == "1");
            self.shell
                .request(surface, Request::LetConnect(app), effect);
        }
        may_decide
    }

    fn fetch(&mut self, surface: Surface, request: &Asked) -> Vec<Effect> {
        let now = self.clock.milliseconds;
        if let Some(host) = self.host(surface) {
            host.unanswered.retain(|waiting| *waiting != request.number);
            host.fetches.add(request, now);
        }
        self.use_internet(surface)
    }

    pub fn stop_pages(&mut self, is_busy: bool) {
        for host in self.slots.iter_mut().flatten() {
            host.desk = None;
            host.loses_order = is_busy;
        }
    }

    fn use_pages(&mut self, surface: Surface, request: &Asked) -> Vec<Effect> {
        let is_elsewhere = request.kind == "page open elsewhere";
        self.fresh_desks += usize::from(is_elsewhere);
        let order = Order {
            kind: if is_elsewhere {
                "page open"
            } else {
                &request.kind
            },
            text: &request.text,
            data: &request.data,
            moment: Moment {
                now: self.clock.milliseconds,
                unix: self.clock.milliseconds,
                seed: self.clock.milliseconds,
                secret: [u32::try_from(self.clock.milliseconds % 1_000_003).unwrap_or(0); 8],
            },
        };
        self.ask(surface, |host| {
            host.unanswered.retain(|waiting| *waiting != request.number);
            if take(&mut host.loses_order) {
                return host.app.answer_with(request.number, &[b"lost".to_vec()]);
            }
            let scale = host.app.scale();
            if let Some(parts) = answer_at_home(&request.kind, &request.text) {
                return host.app.answer_with(request.number, &parts);
            }
            if is_elsewhere {
                host.desk = None;
            }
            let desk = host.desk.get_or_insert_with(|| Desk::new(scale));
            let reply = desk.answer(&order).unwrap_or_default();
            if reply.has_drawn {
                host.app.show_page(desk.canvas())?;
            }
            host.app.answer_with(request.number, &reply.parts)
        })
    }

    fn use_internet(&mut self, surface: Surface) -> Vec<Effect> {
        let mut effects = Vec::new();
        let now = self.clock.milliseconds;
        let may_ask = self.shell.in_front() == surface;
        loop {
            let (app, is_picking) = match surface {
                Surface::Home => (None, true),
                Surface::App(slot) => (
                    self.shell.app_in(slot),
                    self.shell.picks_for(slot).is_some(),
                ),
            };
            let host = match surface {
                Surface::Home => self.home.as_mut(),
                Surface::App(slot) => self.slots[usize::from(slot.0)].as_deref_mut(),
            };
            let Some(host) = host else {
                return effects;
            };
            let mut internet = ForApp {
                internet: &mut self.internet,
                decision: app.and_then(|app| self.connections.may_connect(app.0)),
                is_picking,
                asks_person: false,
            };
            let outcome = host
                .app
                .carry_on(&mut host.fetches, &mut internet, now, may_ask);
            if let Some(app) = app.filter(|_| internet.asks_person) {
                self.shell
                    .request(surface, Request::AskToConnect(app), |effect| {
                        effects.push(effect);
                    });
            }
            let goes_on = matches!(outcome, Ok(true));
            effects.extend(self.settle(surface, outcome.map(drop)));
            if !goes_on {
                return effects;
            }
        }
    }

    fn use_files(&mut self, surface: Surface, request: &Asked) -> Vec<Effect> {
        let Surface::App(slot) = surface else {
            return Vec::new();
        };
        let Some(app) = self.shell.app_in(slot) else {
            return Vec::new();
        };
        let may_change = self.shell.picks_for(slot).is_none();
        let Some(host) = self.slots[usize::from(slot.0)].as_deref_mut() else {
            return Vec::new();
        };
        host.unanswered.retain(|waiting| *waiting != request.number);
        let files = self.files.entry(app.0).or_default();
        let outcome = host.app.answer_about_files(request, files, may_change);
        self.settle(surface, outcome)
    }

    fn use_texts(&mut self, surface: Surface, request: &Asked) -> Vec<Effect> {
        let Surface::App(slot) = surface else {
            return Vec::new();
        };
        let is_messages =
            self.shell.app_in(slot) == Some(MESSAGES) && self.shell.picks_for(slot).is_none();
        let Some(host) = self.slots[usize::from(slot.0)]
            .as_mut()
            .filter(|_| is_messages)
        else {
            return Vec::new();
        };
        host.unanswered.retain(|waiting| *waiting != request.number);
        if request.waits_for_texts() && !take(&mut host.has_new_texts) {
            host.about_texts = Some(request.clone());
            return Vec::new();
        }
        let outcome = host.app.answer_about_texts(request, &mut self.texts);
        self.new_texts.count(self.texts.waiting());
        self.settle(surface, outcome)
    }

    fn tell_about_texts(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        for slot in (0..).map(Slot).take(SLOTS) {
            if self.shell.app_in(slot) != Some(MESSAGES) {
                continue;
            }
            let waiting = self.slots[usize::from(slot.0)]
                .as_deref_mut()
                .and_then(|host| {
                    host.has_new_texts = true;
                    host.about_texts.take()
                });
            if let Some(request) = waiting {
                effects.extend(self.use_texts(Surface::App(slot), &request));
            }
        }
        effects
    }

    fn pick(&mut self, surface: Surface, request: Asked) -> Vec<Effect> {
        let mut effects = Vec::new();
        let picker = request
            .picker()
            .map_or(CONTACTS, |picker| PICKERS[usize::from(picker)]);
        let wanted = Request::Pick(picker);
        let push = |effect| effects.push(effect);
        if self.programs.contains_key(&picker.0)
            && self.shell.request(surface, wanted, push)
            && let Some(host) = self.host(surface)
        {
            host.unanswered.retain(|waiting| *waiting != request.number);
            host.picking = Some(request);
        }
        effects
    }

    fn offer_of(&self, asker: Slot) -> Option<&Asked> {
        let host = self.slots[usize::from(asker.0)].as_ref()?;
        host.picking.as_ref().filter(|request| request.is_saving())
    }

    fn finish_picking(&mut self, surface: Surface, request: &Asked) -> Vec<Effect> {
        let mut effects = Vec::new();
        let Surface::App(slot) = surface else {
            return effects;
        };
        if let (Some(asker), Some(picker)) = (self.shell.picks_for(slot), self.shell.app_in(slot)) {
            let offered = self.offer_of(asker).cloned();
            let name = str::from_utf8(&request.data).unwrap_or_default();
            let files = self.files.get(&picker.0);
            let file = files.and_then(|files| files.get(name)).cloned();
            self.picked = match (request.kind.as_str(), offered, file) {
                ("keep", Some(offered), _) => {
                    let kept = self.files.entry(picker.0).or_default();
                    let name = free_file_name(&offered.text, |name| kept.contains_key(name));
                    let is_kept = name.map(|name| kept.insert(name, offered.data.clone()));
                    (is_kept.map_or_else(String::new, |_| "kept".into()), None)
                }
                ("picked", None, _) => (request.text.clone(), None),
                ("picked file", None, Some(file)) => (request.text.clone(), Some(file)),
                _ => Default::default(),
            };
            self.shell
                .request(surface, Request::EndPick, |effect| effects.push(effect));
        } else {
            self.note(format_args!("{surface:?} was not asked to pick"));
        }
        effects
    }

    fn end_pick(&mut self, asker: Slot) -> Vec<Effect> {
        let (picked, file) = take(&mut self.picked);
        self.ask(Surface::App(asker), |host| {
            let Some(request) = host.picking.take() else {
                return Ok(());
            };
            host.app.answer_picking(&request, &picked, file)
        })
    }

    fn start_app(&mut self, slot: Slot, id: AppId) -> Vec<Effect> {
        let outcome = self
            .open_app(id, self.shell.picks_for(slot))
            .map(|host| self.slots[usize::from(slot.0)] = Some(Box::new(host)));
        self.settle(Surface::App(slot), outcome)
    }

    fn try_passcode(&mut self, passcode: &str) {
        if !is_passcode(passcode.as_bytes()) {
            return;
        }
        let outcome = match self.guard.attempt() {
            None => return,
            Some(Attempt::Create | Attempt::Renew) => {
                self.passcode = Some(passcode.to_owned());
                Outcome::Opened
            }
            Some(Attempt::Unlock) if self.passcode.as_deref() == Some(passcode) => Outcome::Opened,
            Some(Attempt::Unlock) => Outcome::Wrong,
        };
        self.guard.learn(outcome);
    }

    fn carry_out(&mut self, effects: Vec<Effect>) {
        let mut waiting = VecDeque::from(effects);
        while let Some(effect) = waiting.pop_front() {
            let more = self.apply(effect);
            waiting.extend(more);
        }
    }

    fn apply(&mut self, effect: Effect) -> Vec<Effect> {
        match effect {
            Effect::Start(slot, id) => self.start_app(slot, id),
            Effect::StartPicker(slot, id) => {
                self.picked = Default::default();
                self.start_app(slot, id)
            }
            Effect::PickEnded(asker) => self.end_pick(asker),
            Effect::Stop(slot) => {
                self.slots[usize::from(slot.0)] = None;
                Vec::new()
            }
            Effect::Pause(surface) => self.ask(surface, |host| host.app.set_active(false)),
            Effect::Resume(surface) => self.resume(surface),
            Effect::Touch(surface, touch) => {
                let scale = self.look.scale;
                self.ask(surface, |host| {
                    #[expect(clippy::cast_precision_loss)]
                    let place = Point {
                        x: touch.x as f32 / scale,
                        y: touch.y as f32 / scale,
                    };
                    match host.hand.follow(touch, place) {
                        Some(touch) => host.app.touch(touch),
                        None => Ok(()),
                    }
                })
            }
            Effect::StopHome => {
                self.home = None;
                Vec::new()
            }
            Effect::StartHome => match self.open_home() {
                Ok(home) => {
                    self.home = Some(home);
                    self.settle(Surface::Home, Ok(()))
                }
                Err(error) => self.settle(Surface::Home, Err(error)),
            },
            Effect::Report => {
                self.alarms.silence_seen(&self.shell);
                self.new_texts.see(&self.shell);
                let report =
                    Report(&self.shell, &self.guard, &self.alarms, &self.new_texts).to_string();
                let mut effects = self.ask(Surface::Home, |host| host.app.tell("place", &report));
                let shows_board = !self.shell.is_locked();
                if core::mem::replace(&mut self.shows_board, shows_board) != shows_board {
                    effects.extend(self.show_board());
                }
                effects
            }
            Effect::Draw(area) => {
                self.damage = self.damage.union(&area);
                Vec::new()
            }
        }
    }

    fn resume(&mut self, surface: Surface) -> Vec<Effect> {
        let clock = self.clock;
        let mut effects = self.ask(surface, |host| {
            let idle = take(&mut host.idle);
            host.fetches.returned();
            host.app.catch_up_to(clock, idle)?;
            host.app.set_active(true)
        });
        effects.extend(self.use_internet(surface));
        effects
    }

    fn finger(&mut self, finger: u8, phase: Phase, place: Point) {
        let touch = FingerTouch {
            finger,
            phase,
            x: pixels(place.x, self.look.scale),
            y: pixels(place.y, self.look.scale),
        };
        self.fingers[usize::from(finger)] =
            matches!(phase, Phase::Down | Phase::Move).then_some(place);
        let mut effects = Vec::new();
        self.shell.touch(touch, |effect| effects.push(effect));
        self.carry_out(effects);
    }

    fn lift(&mut self, finger: u8, phase: Phase) {
        if let Some(place) = self.fingers[usize::from(finger)] {
            self.finger(finger, phase, place);
        }
    }

    fn compose(&mut self) {
        let minute = self.clock.minute_of_day();
        let blank = if self.preferences.colors.are_dark(minute) {
            0xFF00_0000
        } else {
            0xFFFF_FFFF
        };
        let home = self.home.as_ref().map(|host| host.app.canvas());
        let apps = self
            .slots
            .each_ref()
            .map(|host| host.as_ref().map(|host| host.app.canvas()));
        let canvas = &mut self.canvas;
        self.shell.compose(
            self.damage,
            blank,
            |surface, x, y| {
                let picture = match surface {
                    Surface::Home => home,
                    Surface::App(slot) => apps[usize::from(slot.0)],
                };
                picture.map_or(blank, |picture| picture.pixel(x, y))
            },
            |x, y, color| {
                if let Some(pixel) = canvas.pixel_mut(x, y) {
                    *pixel = color;
                }
            },
        );
    }
}

impl Device for Phone {
    fn touch(&mut self, touch: Touch) -> Result<(), AppError> {
        match touch {
            Touch::Down(place) => self.finger(0, Phase::Down, place),
            Touch::Move(place) => self.finger(0, Phase::Move, place),
            Touch::Up(place) => {
                self.finger(0, Phase::Up, place);
                self.lift(1, Phase::Cancel);
            }
            Touch::Second(place) if self.fingers[1].is_none() => {
                self.finger(1, Phase::Down, place);
            }
            Touch::Second(place) => self.finger(1, Phase::Move, place),
            Touch::SecondUp => self.lift(1, Phase::Up),
            Touch::Cancel => {
                self.lift(0, Phase::Cancel);
                self.lift(1, Phase::Cancel);
            }
        }
        Ok(())
    }

    fn type_key(&mut self, key: &KeyPress) -> Result<(), AppError> {
        let effects = self.ask(self.shell.in_front(), |host| host.app.type_key(key));
        self.carry_out(effects);
        Ok(())
    }

    fn press(&mut self, keys: &str) -> Result<(), AppError> {
        let effects = self.ask(self.shell.in_front(), |host| host.app.press(keys));
        self.carry_out(effects);
        Ok(())
    }

    fn advance(&mut self, milliseconds: u32) -> Result<(), AppError> {
        self.clock.milliseconds += u64::from(milliseconds);
        let front = self.shell.in_front();
        for (number, host) in (0_u8..).zip(&mut self.slots) {
            if let Some(host) = host
                && front != Surface::App(Slot(number))
            {
                host.idle = host.idle.saturating_add(milliseconds);
            }
        }
        let clock = self.clock;
        let pass = |host: &mut Host| {
            host.app.catch_up_to(clock, milliseconds)?;
            for number in take(&mut host.unanswered) {
                host.app.answer(number, &[])?;
            }
            Ok(())
        };
        let mut effects = self.ask(Surface::Home, pass);
        if self.texts.pass_time(clock.milliseconds) {
            self.new_texts.count(self.texts.waiting());
            effects.push(Effect::Report);
            effects.extend(self.tell_about_texts());
        }
        if front != Surface::Home {
            effects.extend(self.ask(front, pass));
            effects.extend(self.use_internet(front));
        }
        self.shell
            .advance(milliseconds, |effect| effects.push(effect));
        if self.guard.advance(milliseconds) | self.alarms.advance(milliseconds) {
            effects.push(Effect::Report);
        }
        self.carry_out(effects);
        Ok(())
    }

    fn next_change(&self) -> Option<u32> {
        let front = match self.shell.in_front() {
            Surface::Home => None,
            Surface::App(slot) => self.slots[usize::from(slot.0)].as_deref(),
        };
        [front, self.home.as_ref()]
            .into_iter()
            .filter_map(|host| {
                let waits = !host?.unanswered.is_empty();
                let change = host?.app.next_change();
                let fetches = host?.fetches.next_change(self.clock.milliseconds);
                let change = change.into_iter().chain(fetches).min();
                if waits { Some(0) } else { change }
            })
            .chain(self.shell.next_change())
            .chain(self.guard.next_change())
            .chain(self.alarms.next_change())
            .chain(self.texts.next_change(self.clock.milliseconds))
            .min()
    }

    fn take_damage(&mut self) -> PixelRect {
        self.compose();
        let damage = take(&mut self.damage);
        PixelRect {
            left: damage.left,
            top: damage.top,
            right: damage.right,
            bottom: damage.bottom,
        }
    }

    fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    fn finish(&mut self) -> io::Result<()> {
        print!("{}", self.take_log());
        Ok(())
    }
}

impl Host {
    fn new(app: App) -> Self {
        Self {
            app,
            hand: Hand::default(),
            idle: 0,
            unanswered: Vec::new(),
            picking: None,
            about_texts: None,
            fetches: Fetches::default(),
            desk: None,
            loses_order: false,
            has_new_texts: true,
        }
    }
}

fn pixels(length: f32, scale: f32) -> i32 {
    #[expect(clippy::cast_possible_truncation)]
    let pixels = (length * scale).round() as i32;
    pixels
}

fn read_widget(text: &str) -> Option<(u32, usize, Extent)> {
    let mut parts = text.split(' ');
    let (app, index, size) = (parts.next()?, parts.next()?, parts.next()?);
    let extent = Extent::HOME
        .into_iter()
        .find(|extent| extent.name() == size)?;
    Some((app.parse().ok()?, index.parse().ok()?, extent))
}
