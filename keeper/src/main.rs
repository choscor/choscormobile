#![no_std]
#![no_main]

extern crate alloc;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use choscormobile_catalog::{
    Access, App, Board, Catalog, Connections, Live, Offer, Permission as Decided, Refusal, Shelf,
    Spot, Stopped, describe_addresses, describe_system, free_file_name,
};
use choscormobile_internet::internet::Addresses;
use choscormobile_internet::wire::addresses_from_words;
use choscormobile_kcore::system::{Message, Status};
use choscormobile_package::{
    About, Extent, MOST_LIVE_BYTES, MOST_WIDGET_SET_BYTES, SIGNED_BYTES, Widget, split_sized,
};
use choscormobile_shell::{Allowance, AppId, MESSAGES, Outcome, SETTINGS};
use choscormobile_slots::running::Running;
use choscormobile_user::clock::{ticks, ticks_to_ns};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{
    Received, Slot, drop_right, is_stopped, notify, random_words, receive, reply, reply_with_right,
    restart, stop,
};
use choscormobile_user::layout::{
    BOARD_BYTES, DELIVERED, DELIVERED_LENGTH, FACES_BYTES, FOR_HOME_BYTES, LIST_BYTES, LIVE_BYTES,
    MOST_PACKAGE_BYTES, PACKAGE_BYTES, PACKAGES, PAGE_SIZE, STORE_WINDOW,
};
use choscormobile_user::shared::Shared;
use choscormobile_user::shell::{
    APPS, FILE, GIVEN, Grant, INSTALLER as INSTALLER_BADGE, INTERNET, KeeperService, LIVE, Order,
    Permission, STORE_WINDOWS_IN_USE, TAKEN, TEXTS as TEXTS_BADGE, Ticket, WIDGETS,
    asked_about_apps, asked_to_connect, has_new_widgets, part_of, passes_from, wants_fresh_pages,
};
use choscormobile_user::store::{Answer, OPEN_WORDS, StoreService, WINDOW_BYTES};
use choscormobile_user::text::Console;
use choscormobile_user::texts::{says_modem_is_silent, wants_texts};
use choscormobile_user::updates::{
    Progress, Wish, answer_about_update, asked_to_update, told_progress,
};
use core::fmt::Write as _;

static BUILT_IN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/apps.pack"));

const WAKES: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const STORE: Slot = Slot(2);
const STORE_SUPERVISION: Slot = Slot(3);
const CONSOLE: Slot = Slot(4);
const TEXTS: Slot = Slot(5);
const TEXTS_SUPERVISION: Slot = Slot(6);
const MODEM_SUPERVISION: Slot = Slot(7);
const NETWORK_SUPERVISION: Slot = Slot(8);
const ENCRYPTION_SUPERVISION: Slot = Slot(9);
const ENCRYPTION: Slot = Slot(10);
const PAGES_SUPERVISION: Slot = Slot(11);
const DRIVER_SUPERVISION: Slot = Slot(12);
const UPDATER_SUPERVISION: Slot = Slot(13);
const INSTALLER_SUPERVISION: Slot = Slot(14);
const INSTALLER: Slot = Slot(15);
const ADDRESS_OF_UPDATES: Option<&str> = option_env!("CHOSCORMOBILE_UPDATES");
const INTERNET_GROUP: &[Slot] = &[
    DRIVER_SUPERVISION,
    NETWORK_SUPERVISION,
    ENCRYPTION_SUPERVISION,
];
const RESTARTED_TOGETHER: [&[Slot]; 3] =
    [&[MODEM_SUPERVISION], &[TEXTS_SUPERVISION], INTERNET_GROUP];
const MOST_RESTARTS: u8 = 8;
const MOST_RESTARTS_OF_PAGES: u8 = 100;
const FRESH_PAGES_IN_A_ROW: u8 = 8;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;
const REST_BETWEEN_FRESH_PAGES: u64 = 2_000;
const WINDOW_OF_TEXTS: u8 = WINDOW + 1;
const WINDOW: u8 = 6;
const WINDOW_OF_INSTALLER: u8 = WINDOW_OF_TEXTS + 1;
const _: () = assert!(WINDOW as usize == APPS);
const SETTINGS_WORD: u64 = 0;
const FIRST_ALARM_WORD: u64 = 1;
const CATALOG: &[u8] = b"catalog";
const CONNECTIONS: &[u8] = b"connections";
const BOARD: &[u8] = b"board";
const AREA_OF_PACKAGES: u32 = 1 << 31;
const AREA_OF_TEXTS: u32 = AREA_OF_PACKAGES - 1;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

struct Keeper {
    shell: KeeperService,
    store: StoreService,
    built_in: Vec<&'static [u8]>,
    catalog: Catalog,
    knows_installed: bool,
    delivered: Option<(Vec<u8>, Offer)>,
    tickets: [Option<(Ticket, u32)>; APPS],
    texts_tickets: [Option<Ticket>; APPS],
    owners: [Option<(Ticket, u32)>; APPS],
    access: Access<APPS>,
    addresses: Addresses,
    board: Board,
    live: Live,
    about_apps: String,
    knows_open_words: bool,
    told_that_system_works: bool,
    version: u32,
    update: Progress,
    wish: Option<Wish>,
    restarts_left: [u8; RESTARTED_TOGETHER.len()],
    restarts_of_pages_left: u8,
    fresh_pages: Allowance,
}

fn main(running: u64) {
    let built_in = built_in_packages();
    let mut keeper = Keeper {
        shell: KeeperService(SHELL),
        store: StoreService::new(STORE, STORE_WINDOW),
        catalog: Catalog::new(about_every(&built_in)),
        built_in,
        knows_installed: false,
        delivered: delivered(),
        tickets: [None; APPS],
        texts_tickets: [None; APPS],
        owners: [None; APPS],
        access: Access::LOCKED,
        addresses: Addresses::default(),
        board: Board::default(),
        live: Live::default(),
        about_apps: String::new(),
        knows_open_words: false,
        told_that_system_works: false,
        version: Running::from_word(running).map_or(0, |running| running.version),
        update: Progress::Idle,
        wish: None,
        restarts_left: [MOST_RESTARTS; RESTARTED_TOGETHER.len()],
        restarts_of_pages_left: MOST_RESTARTS_OF_PAGES,
        fresh_pages: Allowance::full(FRESH_PAGES_IN_A_ROW, REST_BETWEEN_FRESH_PAGES),
    };
    let _ = keeper.store.lock();
    keeper.list();
    keeper.check();
    loop {
        keeper.carry_out_orders();
        keeper.restart_stopped();
        let request = receive(WAKES);
        match request.status {
            Status::Completed => keeper.answer(&request),
            Status::Denied => return,
            _ => {}
        }
    }
}

fn outcome(problem: Answer) -> Outcome {
    match problem {
        Answer::NoStore => Outcome::Missing,
        Answer::Locked | Answer::AlreadyExists => Outcome::Closed,
        problem => {
            note("the storage does not open", problem);
            Outcome::Failed
        }
    }
}

fn note(what: &str, problem: Answer) {
    let _ = writeln!(Console(CONSOLE), "{what}: {problem:?}");
}

fn built_in_packages() -> Vec<&'static [u8]> {
    let mut rest = BUILT_IN;
    let mut packages = Vec::new();
    while let Some((_, after)) = split_sized(rest)
        && let Some((package, after)) = split_sized(after)
    {
        packages.push(package);
        rest = after;
    }
    packages
}

fn delivered() -> Option<(Vec<u8>, Offer)> {
    let mut length = [0; 8];
    Shared::new(DELIVERED_LENGTH, length.len()).load(&mut length);
    let length = usize::try_from(u64::from_le_bytes(length)).ok()?;
    if length == 0 || length > MOST_PACKAGE_BYTES {
        return None;
    }
    let mut package = vec![0; length];
    Shared::new(DELIVERED, length).load(&mut package);
    let offer = Offer::read(&package);
    package.drain(..SIGNED_BYTES.min(length));
    Some((package, offer))
}

fn about_every(packages: &[&[u8]]) -> Vec<App> {
    let about = |package: &&[u8]| About::read(package).as_ref().map(App::from);
    packages
        .iter()
        .map(|package| about(package).unwrap_or_default())
        .collect()
}

const fn area_of(app: u32) -> Option<u32> {
    match app.checked_add(1) {
        Some(area) if area < AREA_OF_TEXTS => Some(area),
        _ => None,
    }
}

impl Keeper {
    fn restart_stopped(&mut self) {
        for (group, left) in RESTARTED_TOGETHER.into_iter().zip(&mut self.restarts_left) {
            if *left > 0 && group.iter().any(|process| is_stopped(*process)) {
                *left -= 1;
                for process in group {
                    stop(*process);
                }
                for process in group {
                    restart(*process, 0);
                }
            }
        }
        if self.update == Progress::Working && is_stopped(INSTALLER_SUPERVISION) {
            self.update = Progress::Failed;
        }
        if self.restarts_of_pages_left > 0 && is_stopped(PAGES_SUPERVISION) {
            self.restarts_of_pages_left -= 1;
            restart(PAGES_SUPERVISION, 0);
        }
    }

    fn carry_out_orders(&mut self) {
        while let Some(order) = self.shell.next_order() {
            self.carry_out(order);
        }
    }

    fn answer(&mut self, request: &Received) {
        if request.badge == INTERNET {
            let [first, addresses @ ..] = request.message.0;
            self.addresses = addresses_from_words(addresses);
            reply(passes_from(&self.access.passes(), first));
            return;
        }
        if request.badge == INSTALLER_BADGE {
            self.answer_installer(request);
            return;
        }
        if wants_texts(request.message.0) {
            self.answer_about_texts(request);
            return;
        }
        if let Some((ticket, offset)) = asked_about_apps(request.message.0) {
            self.answer_about_apps(request.badge, ticket, offset);
            return;
        }
        if let Some((ticket, asks_person)) = asked_to_connect(request.message.0) {
            self.answer_about_connection(request.badge, ticket, asks_person);
            return;
        }
        if let Some((ticket, wish)) = asked_to_update(request.message.0) {
            self.carry_out_orders();
            let is_settings = self.owner(request.badge, ticket).map(AppId) == Some(SETTINGS);
            let wish = wish.filter(|_| is_settings);
            reply(answer_about_update(wish.map(|wish| self.update(wish))));
            return;
        }
        if let Some(ticket) = wants_fresh_pages(request.message.0) {
            let may_ask = self.owner(request.badge, ticket).is_some()
                && self
                    .fresh_pages
                    .may_go_on(ticks_to_ns(ticks()) / NANOSECONDS_PER_MILLISECOND);
            let is_fresh = may_ask && {
                stop(PAGES_SUPERVISION);
                restart(PAGES_SUPERVISION, 0) == Status::Completed
            };
            reply(Message([is_fresh.into(), 0, 0, 0]));
            return;
        }
        if let Some((ticket, are_live)) = has_new_widgets(request.message.0) {
            reply(Message::default());
            match self.owner(request.badge, ticket) {
                Some(app) if are_live => self.learn_live(app),
                Some(app) => self.learn_widgets(app),
                None => {}
            }
            return;
        }
        if request.badge == TEXTS_BADGE && says_modem_is_silent(request.message.0) {
            stop(MODEM_SUPERVISION);
            reply(Message::default());
            return;
        }
        if request.badge == TEXTS_BADGE {
            reply_once(
                self.store
                    .grant_with_deposits(AREA_OF_TEXTS, WINDOW_OF_TEXTS)
                    .ok(),
            );
            return;
        }
        let right = self
            .claimed(request)
            .and_then(|(slot, app)| self.store.grant(area_of(app)?, slot).ok());
        reply_once(right);
    }

    fn update(&mut self, wish: Wish) -> Progress {
        match wish {
            Wish::Start => {
                stop(INSTALLER_SUPERVISION);
                self.wish = None;
                let has_started = restart(INSTALLER_SUPERVISION, 0) == Status::Completed;
                self.update = if has_started {
                    Progress::Working
                } else {
                    Progress::Failed
                };
            }
            Wish::Add | Wish::Finish if self.update == Progress::Ready => {
                self.wish = Some(wish);
                self.update = Progress::Working;
                notify(INSTALLER);
            }
            Wish::Look | Wish::Add | Wish::Finish => {}
        }
        self.update
    }

    fn answer_installer(&mut self, request: &Received) {
        let Some(progress) = told_progress(request.message.0) else {
            let right = area_of(SETTINGS.0)
                .and_then(|area| self.store.grant(area, WINDOW_OF_INSTALLER).ok());
            reply_once(right);
            return;
        };
        let wish = self.wish.take();
        if wish.is_none() {
            self.update = progress;
        }
        reply(Message([wish.map_or(0, |wish| wish as u64), 0, 0, 0]));
    }

    fn answer_about_texts(&mut self, request: &Received) {
        let slot = request.badge.checked_sub(1);
        let ticket = slot
            .and_then(|slot| usize::try_from(slot).ok())
            .and_then(|slot| self.texts_tickets.get_mut(slot))
            .and_then(|place| place.take_if(|ticket| ticket.0 == request.message.0[0]));
        if ticket.is_some() {
            reply_with_right(Message::default(), TEXTS);
        } else {
            reply(Message::default());
        }
    }

    fn answer_about_apps(&mut self, badge: u64, ticket: Ticket, offset: u64) {
        if self.owner(badge, ticket).map(AppId) != Some(SETTINGS) {
            reply(Message::default());
            return;
        }
        if offset == 0 {
            self.carry_out_orders();
            self.about_apps = self.describe_space().unwrap_or_default();
        }
        reply(part_of(self.about_apps.as_bytes(), offset));
    }

    fn answer_about_connection(&mut self, badge: u64, ticket: Ticket, asks_person: bool) {
        self.carry_out_orders();
        let app = self.owner(badge, ticket);
        let slot = badge
            .checked_sub(1)
            .and_then(|slot| u8::try_from(slot).ok());
        let (Some(app), Some(slot), Some(fresh)) = (app, slot, random_words()) else {
            reply(Message::default());
            return;
        };
        let permission = self.change_access(|access| access.ask(slot.into(), fresh));
        reply(Permission::to_message(permission.map(
            |permission| match permission {
                Decided::Allowed { pass } => Permission::Allowed { pass },
                Decided::Refused => Permission::Refused,
                Decided::Undecided => Permission::Undecided,
            },
        )));
        if permission == Some(Decided::Undecided) && asks_person {
            self.shell.wants_to_connect(slot, app);
        }
    }

    fn change_access<T>(&mut self, work: impl FnOnce(&mut Access<APPS>) -> T) -> T {
        let before = self.access.passes();
        let done = work(&mut self.access);
        if self.access.passes() != before {
            notify(ENCRYPTION);
        }
        done
    }

    fn decide_to_connect(&mut self, app: u32, is_allowed: bool) {
        let is_known = self.catalog.apps().any(|(number, _)| number == app);
        if is_known && self.change_access(|access| access.decide(app, is_allowed)) {
            self.save_connections();
        }
    }

    fn load_connections(&mut self) {
        let mut bytes = Vec::new();
        let found = read(&mut self.store, CONNECTIONS, |_, part| {
            bytes.extend_from_slice(part);
        });
        let connections = match found {
            Ok(_) => Connections::unpack(&bytes).unwrap_or_default(),
            Err(Answer::NotFound) => Connections::default(),
            Err(problem) => {
                note("who may use the internet can't be read", problem);
                return;
            }
        };
        self.change_access(|access| access.unlock(connections));
    }

    fn save_connections(&mut self) {
        let Some(connections) = self.access.connections() else {
            return;
        };
        if let Err(problem) = self.store.save(CONNECTIONS, &connections.pack()) {
            note("who may use the internet was not saved", problem);
        }
    }

    fn owner(&self, badge: u64, ticket: Ticket) -> Option<u32> {
        let slot = usize::try_from(badge.checked_sub(1)?).ok()?;
        let (known, app) = (*self.owners.get(slot)?)?;
        (known == ticket).then_some(app)
    }

    fn describe_space(&self) -> Option<String> {
        let space = self.store.space().ok()?;
        let used = |app: u32| {
            [area_of(app), Some(app | AREA_OF_PACKAGES)]
                .into_iter()
                .flatten()
                .filter_map(|area| self.store.used(area).ok())
                .sum()
        };
        let unknown = Connections::default();
        let connections = self.access.connections().unwrap_or(&unknown);
        let Addresses { v4, v6 } = self.addresses;
        let about = self.catalog.describe_space(space, used, connections);
        let about = about + &describe_addresses(v4, v6);
        Some(about + &describe_system(self.version, ADDRESS_OF_UPDATES))
    }

    fn claimed(&mut self, request: &Received) -> Option<(u8, u32)> {
        let slot = u8::try_from(request.badge.checked_sub(1)?).ok()?;
        let place = self.tickets.get_mut(usize::from(slot))?;
        let (_, app) = place.take_if(|(ticket, _)| ticket.0 == request.message.0[0])?;
        Some((slot, app))
    }

    fn carry_out(&mut self, order: Order) {
        match order {
            Order::Create(passcode) => {
                let made = self.store.create(passcode.bytes());
                self.open(made);
            }
            Order::Unlock(passcode) => {
                let opened = self.store.unlock(passcode.bytes());
                self.open(opened);
            }
            Order::Renew(passcode) => {
                let outcome = match self.store.change_passcode(passcode.bytes()) {
                    Ok(()) => Outcome::Opened,
                    Err(problem) => {
                        note("the passcode was not changed", problem);
                        self.lock();
                        Outcome::Closed
                    }
                };
                self.report(outcome);
            }
            Order::KeepSettings(word) => {
                if let Err(problem) = self.store.keep_open_word(SETTINGS_WORD, word) {
                    note("the settings were not saved", problem);
                }
            }
            Order::KeepAlarm { place, word } => {
                let kept = self.store.keep_open_word(FIRST_ALARM_WORD + place, word);
                if let Err(problem) = kept {
                    note("an alarm was not saved", problem);
                }
            }
            Order::Lock => self.lock(),
            Order::Check => self.check(),
            Order::Grant(grant) => self.grant(&grant),
            Order::List => self.list(),
            Order::Install => {
                if let Some((package, mut offer)) = self.delivered.take()
                    && let Err(refusal) = self.install(&package, &offer)
                {
                    offer.refusal = Some(refusal);
                    self.delivered = Some((package, offer));
                }
                self.list();
            }
            Order::Decline => {
                self.delivered = None;
                self.list();
            }
            Order::Copy { from, to, is_offer } => {
                let outcome = self.copy(from, to, is_offer);
                if let Err(problem) = outcome {
                    note("a file was not handed over", problem);
                }
                self.shell.copied(outcome.is_ok());
            }
            Order::PlaceWidget { app, index, extent } => {
                let places = (usize::try_from(index), usize::try_from(extent));
                if let (Ok(index), Ok(extent)) = places
                    && let Some(extent) = Extent::HOME.get(extent)
                    && self.board.place(app, index, *extent)
                {
                    self.save_board();
                    self.show_board();
                }
            }
            Order::HideLive(app) => {
                if self.live.forget(app) {
                    self.show_live();
                }
            }
            Order::TakeWidget(number) => {
                if self.board.take_away(number) {
                    self.save_board();
                    self.show_board();
                }
            }
            Order::DecideToConnect { app, is_allowed } => self.decide_to_connect(app, is_allowed),
            Order::Disconnect(slot) => self.change_access(|access| access.leave(slot.into())),
            Order::Remove(app) => {
                if let Err(problem) = self.remove(app) {
                    note("an app was not removed", problem);
                }
                self.list();
            }
        }
    }

    fn lock(&mut self) {
        let _ = self.store.lock();
        self.change_access(Access::lock);
        self.forget_installed();
        self.board = Board::default();
        self.show_board();
        notify(TEXTS);
    }

    fn open(&mut self, answer: Result<(), Answer>) {
        let outcome = match answer {
            Ok(()) => {
                self.restarts_left = [MOST_RESTARTS; RESTARTED_TOGETHER.len()];
                self.restarts_of_pages_left = MOST_RESTARTS_OF_PAGES;
                notify(TEXTS);
                self.load_catalog();
                self.load_connections();
                self.load_board();
                self.show_board();
                self.list();
                self.tell_that_system_works();
                Outcome::Opened
            }
            Err(Answer::WrongPasscode) => Outcome::Wrong,
            Err(problem) => outcome(problem),
        };
        self.report(outcome);
    }

    fn tell_that_system_works(&mut self) {
        if !self.told_that_system_works {
            self.told_that_system_works = restart(UPDATER_SUPERVISION, 0) == Status::Completed;
        }
    }

    fn check(&mut self) {
        let state = self.state();
        if !self.knows_open_words && matches!(state, Outcome::Closed | Outcome::Opened) {
            self.knows_open_words = self.tell_open_words().is_ok();
        }
        self.report(state);
    }

    fn tell_open_words(&self) -> Result<(), Answer> {
        let settings = self.store.open_word(SETTINGS_WORD)?;
        self.shell.knows_settings(settings);
        for place in 0..OPEN_WORDS as u64 - FIRST_ALARM_WORD {
            let alarm = self.store.open_word(FIRST_ALARM_WORD + place)?;
            if alarm != 0 {
                self.shell.knows_alarm(place, alarm);
            }
        }
        Ok(())
    }

    fn report(&self, outcome: Outcome) {
        let wrong_tries = self
            .store
            .wrong_tries()
            .map_or(u8::MAX, |wrong| u8::try_from(wrong).unwrap_or(u8::MAX));
        self.shell.report(outcome, wrong_tries);
    }

    fn state(&self) -> Outcome {
        let answer = match self.store.state() {
            Err(Answer::NoReply) if is_stopped(STORE_SUPERVISION) => {
                restart(STORE_SUPERVISION, STORE_WINDOWS_IN_USE);
                self.store.state()
            }
            answer => answer,
        };
        answer.map_or_else(outcome, |()| Outcome::Opened)
    }

    fn forget_installed(&mut self) {
        self.catalog = Catalog::new(about_every(&self.built_in));
        self.knows_installed = false;
    }

    fn load_catalog(&mut self) {
        self.forget_installed();
        let mut bytes = Vec::new();
        let found = read(&mut self.store, CATALOG, |_, part| {
            bytes.extend_from_slice(part);
        });
        let catalog = match found {
            Err(Answer::NotFound) => Some(Catalog::new(about_every(&self.built_in))),
            Err(problem) => {
                note("the list of apps can't be read", problem);
                None
            }
            Ok(_) => Catalog::unpack(about_every(&self.built_in), &bytes),
        };
        if let Some(catalog) = catalog {
            self.catalog = catalog;
            self.knows_installed = true;
        }
    }

    fn list(&mut self) {
        let offer = self.delivered.as_mut().map(|(_, offer)| {
            offer.compare(&self.catalog);
            &*offer
        });
        let text = self.catalog.describe(offer);
        hand_over(
            Shared::new(PACKAGES, LIST_BYTES),
            LIST_BYTES,
            text.as_bytes(),
        );
        self.shell.listed();
    }

    fn learn_live(&mut self, app: u32) {
        let cards = self.load(app, LIVE, MOST_LIVE_BYTES);
        if cards.is_some_and(|cards| self.live.show(app, &cards)) {
            self.show_live();
        }
    }

    fn show_live(&self) {
        let region = Shared::new(PACKAGES + FOR_HOME_BYTES - LIVE_BYTES, LIVE_BYTES);
        hand_over(region, LIVE_BYTES, &self.live.pack());
        self.shell.listed();
    }

    fn learn_widgets(&mut self, app: u32) {
        let widgets = self.load_widgets(app).unwrap_or_default();
        let has_changed = self.knows_installed && self.board.learn(app, &widgets);
        if has_changed {
            self.save_board();
        }
        if has_changed || self.board.shows(app) {
            self.show_board();
        }
    }

    fn load_widgets(&self, app: u32) -> Option<Vec<Widget>> {
        Widget::read_all(&self.load(app, WIDGETS, MOST_WIDGET_SET_BYTES)?)
    }

    fn load(&self, app: u32, name: &[u8], most: usize) -> Option<Vec<u8>> {
        let right = self.store.grant(area_of(app)?, WINDOW).ok()?;
        let mut store = StoreService::new(right, STORE_WINDOW);
        let mut bytes = Vec::new();
        let found = read(&mut store, name, |_, part| {
            if bytes.len() <= most {
                bytes.extend_from_slice(part);
            }
        });
        drop_right(right);
        found.ok()?;
        Some(bytes)
    }

    fn load_board(&mut self) {
        let mut bytes = Vec::new();
        let found = read(&mut self.store, BOARD, |_, part| {
            bytes.extend_from_slice(part);
        });
        self.board = match found {
            Ok(_) => Board::unpack(&bytes).unwrap_or_default(),
            Err(_) => Board::default(),
        };
    }

    fn save_board(&mut self) {
        if let Err(problem) = self.store.save(BOARD, &self.board.pack()) {
            note("the widgets were not saved", problem);
        }
    }

    fn show_board(&self) {
        let text = self.board.describe();
        let faces = self.board.faces(|app| self.load_widgets(app));
        let board = PACKAGES + LIST_BYTES;
        hand_over(
            Shared::new(board, BOARD_BYTES),
            BOARD_BYTES,
            whole_lines(&text, BOARD_BYTES - PAGE_SIZE),
        );
        hand_over(
            Shared::new(board + BOARD_BYTES, FACES_BYTES),
            FACES_BYTES,
            &faces,
        );
        self.shell.listed();
    }

    fn grant(&mut self, grant: &Grant) {
        let slot = usize::from(grant.slot);
        let Some(place) = self.tickets.get_mut(slot) else {
            return;
        };
        *place = None;
        self.change_access(|access| access.leave(slot));
        self.texts_tickets[slot] = None;
        self.owners[slot] = None;
        let is_known = self.catalog.apps().any(|(number, _)| number == grant.app);
        if !is_known || grant.needs_package && self.place_package(slot, grant.app).is_err() {
            self.shell.cant_open(grant.slot, grant.ticket);
            return;
        }
        self.tickets[slot] = Some((grant.ticket, grant.app));
        if AppId(grant.app) == MESSAGES {
            self.texts_tickets[slot] = Some(grant.ticket);
        }
        self.owners[slot] = Some((grant.ticket, grant.app));
        self.change_access(|access| access.start(slot, grant.app));
        self.shell.is_ready(grant.slot, grant.ticket);
    }

    fn place_package(&mut self, slot: usize, app: u32) -> Result<(), Answer> {
        let start = PACKAGES + FOR_HOME_BYTES + slot * PACKAGE_BYTES;
        let mut region = Shared::new(start, PACKAGE_BYTES);
        if let Some(package) = self.built_in.get(app as usize) {
            hand_over(region, PACKAGE_BYTES, package);
            return Ok(());
        }
        region.clear(PACKAGE_BYTES);
        let file = self.catalog.spot(app).ok_or(Answer::NotFound)?.file();
        let mut store = StoreShelf(&mut self.store).packages(app)?;
        let length = read(&mut store, file.as_bytes(), |offset, part| {
            if offset + part.len() <= MOST_PACKAGE_BYTES {
                region.store(PAGE_SIZE + offset, part);
            }
        })?;
        region.store(0, &length.to_le_bytes());
        Ok(())
    }

    fn install(&mut self, package: &[u8], offer: &Offer) -> Result<(), Refusal> {
        if !self.knows_installed {
            return Err(Refusal::Damaged);
        }
        if let Some(app) = self.catalog.check(&offer.app)? {
            self.take_tickets(app);
        }
        let mut disk = StoreShelf(&mut self.store);
        let app = offer.app.clone();
        match self.catalog.install_on(&mut disk, app, package) {
            Ok(None) => Ok(()),
            Ok(Some(problem)) => {
                note("an old package was not removed", problem);
                Ok(())
            }
            Err(Stopped::Refused(refusal)) => Err(refusal),
            Err(Stopped::Unsure(problem)) => {
                note("an app was not installed", problem);
                self.load_catalog();
                Err(Refusal::NoSpace)
            }
        }
    }

    fn take_tickets(&mut self, app: u32) {
        for ticket in &mut self.tickets {
            ticket.take_if(|(_, owner)| *owner == app);
        }
    }

    fn copy(&self, from: u32, to: u32, is_offer: bool) -> Result<(), Answer> {
        let area = |app| area_of(app).ok_or(Answer::BadRequest);
        let giver = self.store.grant(area(from)?, WINDOW)?;
        let outcome = self.store.grant(area(to)?, WINDOW).and_then(|taker| {
            let mut source = StoreService::new(giver, STORE_WINDOW);
            let mut target = StoreService::new(taker, STORE_WINDOW);
            let mut part = vec![0; WINDOW_BYTES];
            let name = if is_offer {
                self.free_name(&mut target)
            } else {
                Some(TAKEN.to_vec())
            };
            let outcome = name
                .ok_or(Answer::BadRequest)
                .and_then(|name| source.copy(GIVEN, &mut target, &name, &mut part));
            drop_right(taker);
            outcome.and_then(|()| source.remove(GIVEN))
        });
        drop_right(giver);
        outcome
    }

    fn free_name(&self, target: &mut StoreService) -> Option<Vec<u8>> {
        let stored = |name: &str| [FILE, name.as_bytes()].concat();
        let mut wanted = Vec::new();
        self.shell
            .read_offered(|part| wanted.extend_from_slice(part));
        let wanted = String::from_utf8(wanted).ok()?;
        let is_taken =
            |name: &str| target.read(&stored(name), 0, &mut [0]) != Err(Answer::NotFound);
        free_file_name(&wanted, is_taken).map(|name| stored(&name))
    }

    fn remove(&mut self, app: u32) -> Result<(), Answer> {
        self.take_tickets(app);
        let mut disk = StoreShelf(&mut self.store);
        match self.catalog.remove_from(&mut disk, app) {
            Ok(true) => {
                if self.live.forget(app) {
                    self.show_live();
                }
                if self.change_access(|access| access.forget(app)) {
                    self.save_connections();
                }
                if self.board.forget(app) {
                    self.save_board();
                    self.show_board();
                }
                Ok(())
            }
            Ok(false) => Err(Answer::NotAllowed),
            Err(problem) => {
                self.load_catalog();
                Err(problem)
            }
        }
    }
}

struct StoreShelf<'a>(&'a mut StoreService);

impl StoreShelf<'_> {
    fn packages(&self, app: u32) -> Result<StoreService, Answer> {
        let right = self.0.grant(app | AREA_OF_PACKAGES, WINDOW)?;
        Ok(StoreService::new(right, STORE_WINDOW))
    }

    fn remove_area(&self, area: u32) -> Result<(), Answer> {
        match self.0.remove_app(area) {
            Err(Answer::NotFound) => Ok(()),
            answer => answer,
        }
    }
}

impl Shelf for StoreShelf<'_> {
    type Problem = Answer;

    fn save_package(&mut self, app: u32, spot: Spot, package: &[u8]) -> Result<(), Answer> {
        self.packages(app)?.save(spot.file().as_bytes(), package)
    }

    fn remove_package(&mut self, app: u32, spot: Spot) -> Result<(), Answer> {
        self.packages(app)?.remove(spot.file().as_bytes())
    }

    fn remove_data(&mut self, app: u32) -> Result<(), Answer> {
        self.remove_area(area_of(app).ok_or(Answer::BadRequest)?)
    }

    fn remove_packages(&mut self, app: u32) -> Result<(), Answer> {
        self.remove_area(app | AREA_OF_PACKAGES)
    }

    fn save_catalog(&mut self, catalog: &[u8]) -> Result<(), Answer> {
        self.0.save(CATALOG, catalog)
    }
}

fn reply_once(right: Option<Slot>) {
    let Some(right) = right else {
        reply(Message::default());
        return;
    };
    reply_with_right(Message::default(), right);
    drop_right(right);
}

fn whole_lines(text: &str, most: usize) -> &[u8] {
    let bytes = text.as_bytes();
    let Some(cut) = bytes.get(..most) else {
        return bytes;
    };
    let end = cut.iter().rposition(|byte| *byte == b'\n');
    &cut[..end.map_or(0, |end| end + 1)]
}

fn hand_over(mut region: Shared, length: usize, contents: &[u8]) {
    let contents = &contents[..contents.len().min(length - PAGE_SIZE)];
    region.clear(length);
    region.store(PAGE_SIZE, contents);
    region.store(0, &(contents.len() as u64).to_le_bytes());
}

fn read(
    store: &mut StoreService,
    name: &[u8],
    mut take: impl FnMut(usize, &[u8]),
) -> Result<u64, Answer> {
    let mut part = vec![0; WINDOW_BYTES];
    let mut offset = 0;
    loop {
        let (length, copied) = store.read(name, offset as u64, &mut part)?;
        take(offset, &part[..copied]);
        offset += copied;
        if offset as u64 >= length {
            return Ok(length);
        }
        if copied == 0 {
            return Err(Answer::Damaged);
        }
    }
}
