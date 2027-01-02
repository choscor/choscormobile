mod forms;
mod frames;
pub(crate) mod reading;

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{Canvas, Mark, Scene};

use crate::address;
use crate::css::conditions::Surroundings;
use crate::css::kinds::{Overflow, Panning};
use crate::css::selectors::input_kind;
use crate::dom::{Document, Element, NodeId};
use crate::family::Family;
use crate::layout::{Fragment, Piece, Point, hides};
use crate::page::{Drawn, Kind, Page};
use crate::paint::{Hit, Scrolls};
use crate::scripts::{Action, Stage, Start, Touching, has_scripts};
pub use crate::scripts::{Answer, Question};

use frames::{Aim, Frame, Held, Manner};
pub use reading::read;

const SCRIPT_BYTES: usize = 32 << 20;
const SCRIPT_STEPS: u64 = 250_000_000;
const FRAME: u64 = 16;
const WIDE_PAGE: f32 = 980.0;
const TAP_REACH: f32 = 8.0;
const TAP_LIMIT: f32 = 10.0;
const SLOWEST: f32 = 0.02;
const MILLISECONDS_TO_SLOW: f32 = 325.0;
const MOST_MILLISECONDS: f32 = 64.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Fetch {
        kind: Kind,
        address: Rc<str>,
    },
    Open(String),
    Send {
        address: String,
        kind: String,
        body: Vec<u8>,
    },
    Type {
        text: String,
        is_secret: bool,
        is_long: bool,
        kind: String,
    },
    StopTyping,
    Rename {
        address: String,
        is_new: bool,
    },
    Reload,
    Go(i32),
    Ask(Question),
    Keep {
        is_session: bool,
        data: Vec<u8>,
    },
    Cookie(String),
    Choose {
        options: Vec<String>,
        chosen: usize,
    },
    Leave(Box<Self>),
    Load {
        frame: u32,
        speaker: u32,
        is_opaque: bool,
        address: String,
        sending: Option<(String, Vec<u8>)>,
    },
    Inside {
        document: u32,
        speaker: u32,
        is_opaque: bool,
        wish: Box<Self>,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Opening<'a> {
    pub address: &'a str,
    pub file: &'a [u8],
    pub charset: Option<&'a str>,
    pub size: (i32, i32),
    pub scale: f32,
    pub is_dark: bool,
    pub language: &'a str,
    pub zone_minutes: f64,
    pub now: u64,
    pub unix: u64,
    pub seed: u64,
    pub secret: [u32; 8],
    pub cookies: &'a str,
    pub stored: [&'a [u8]; 2],
    pub most_bytes: usize,
    pub most_steps: u64,
    pub family: Option<&'a Family>,
}

impl Default for Opening<'_> {
    fn default() -> Self {
        Self {
            address: "",
            file: b"",
            charset: None,
            size: (0, 0),
            scale: 1.0,
            is_dark: false,
            language: "en",
            zone_minutes: 0.0,
            now: 0,
            unix: 0,
            seed: 0,
            secret: [0; 8],
            cookies: "",
            stored: [b"", b""],
            most_bytes: SCRIPT_BYTES,
            most_steps: SCRIPT_STEPS,
            family: None,
        }
    }
}

struct Finger {
    start: Point,
    last: Point,
    at: u64,
    holder: Option<NodeId>,
    has_moved: bool,
    is_blocked: bool,
    speed: Point,
}

struct Glide {
    holder: Option<NodeId>,
    speed: Point,
    at: u64,
}

struct Shown {
    drawn: Rc<Drawn>,
    at: (i32, i32),
    above: Vec<Mark>,
    hits: Vec<Hit>,
    is_new: bool,
}

#[expect(clippy::struct_excessive_bools)]
pub struct Tab {
    pub page: Page,
    address: String,
    scale: f32,
    view: Point,
    scroll: Point,
    scrolls: Scrolls,
    shown: Option<Shown>,
    below: Canvas,
    finger: Option<Finger>,
    glide: Option<Glide>,
    wishes: Vec<Wish>,
    choosing: Option<NodeId>,
    stage: Option<Box<Stage>>,
    time: u64,
    ahead: f64,
    framed: u64,
    typing: Option<(NodeId, String)>,
    seeks: Option<String>,
    is_tapping: bool,
    has_told_drawn: bool,
    logs: Vec<String>,
    must_show_focus: bool,
    density: f32,
    least_wide: f32,
    returns_to: f32,
    has_moved_inside: bool,
    manner: Manner,
    frames: Vec<Frame>,
    frames_at: Option<u64>,
    held: Option<Held>,
    typing_in: Option<u32>,
}

#[expect(clippy::cast_precision_loss)]
const fn pixels(value: i32) -> f32 {
    value as f32
}

#[expect(clippy::cast_precision_loss)]
const fn milliseconds(time: u64) -> f64 {
    time as f64
}

#[expect(clippy::cast_possible_truncation)]
fn nearest(value: f32) -> i32 {
    math::round(f64::from(value)) as i32
}

fn elapsed(from: u64, to: u64) -> f32 {
    let wait = u16::try_from(to.saturating_sub(from)).unwrap_or(u16::MAX);
    f32::from(wait)
}

fn is_made_for_phones(document: &Document) -> bool {
    document.descendants(Document::ROOT).any(|id| {
        document.element(id).is_some_and(|element| {
            let name = element.attribute("name").unwrap_or_default();
            element.is("meta")
                && name.eq_ignore_ascii_case("viewport")
                && element
                    .attribute("content")
                    .is_some_and(|content| content.contains("width"))
        })
    })
}

impl Tab {
    #[must_use]
    pub fn open(opening: Opening<'_>) -> Self {
        let Opening {
            address,
            size,
            scale,
            is_dark,
            now,
            unix,
            ..
        } = opening;
        let family = opening.family.cloned().unwrap_or_default();
        let is_frame = family.depth > 0;
        let text = read(opening.file, opening.charset);
        let density = scale;
        let mut view = (pixels(size.0) / scale, pixels(size.1) / scale);
        let mut scale = scale;
        let mut document = crate::html::parse(&text, true);
        let runs_scripts = family.freedom.runs_scripts && has_scripts(&document);
        if !runs_scripts && text.contains("<noscript") {
            document = crate::html::parse(&text, false);
        }
        let around = |view: Point, density: f32| Surroundings {
            view,
            density,
            is_dark,
            runs_scripts,
            ..Surroundings::default()
        };
        let least_wide = if is_frame || is_made_for_phones(&document) {
            0.0
        } else {
            WIDE_PAGE
        };
        if view.0 < least_wide {
            scale *= view.0 / least_wide;
            view = (least_wide, view.1 * least_wide / view.0);
        }
        let around = around(view, scale);
        let unix = milliseconds(unix);
        let ahead = unix - milliseconds(now);
        let stage = runs_scripts.then(|| {
            document = Document::new();
            let blank = Page::of(address, Document::new(), around);
            let start = Start {
                address,
                language: opening.language,
                now: unix,
                zone: opening.zone_minutes * 60_000.0,
                seed: opening.seed,
                secret: opening.secret,
                cookies: opening.cookies,
                stored: opening.stored,
                most_bytes: opening.most_bytes,
                most_steps: opening.most_steps,
            };
            Box::new(Stage::new(&text, blank, start))
        });
        let fragment = address.split_once('#').map(|(_, fragment)| fragment);
        let mut page = Page::of(address, document, around);
        page.join(family);
        let mut tab = Self {
            page,
            address: String::from(address),
            scale,
            view,
            scroll: (0.0, 0.0),
            scrolls: Scrolls::new(),
            shown: None,
            below: Canvas::new(size.0, size.1),
            finger: None,
            glide: None,
            wishes: Vec::new(),
            choosing: None,
            stage,
            time: now,
            ahead,
            framed: now,
            typing: None,
            seeks: fragment.map(String::from),
            is_tapping: false,
            has_told_drawn: false,
            logs: Vec::new(),
            must_show_focus: false,
            density,
            least_wide,
            returns_to: 0.0,
            has_moved_inside: false,
            manner: Manner {
                is_dark,
                language: opening.language.into(),
                zone_minutes: opening.zone_minutes,
                seed: opening.seed,
                secret: opening.secret,
            },
            frames: Vec::new(),
            frames_at: None,
            held: None,
            typing_in: None,
        };
        tab.with_stage(Stage::proceed);
        tab
    }

    #[must_use]
    pub fn title(&self) -> String {
        let document = &self.page.document;
        let title = document.descendants(Document::ROOT).find(|id| {
            document
                .element(*id)
                .is_some_and(|element| element.is("title"))
        });
        let text = title.map_or_else(String::new, |id| document.text(id));
        let words: Vec<&str> = text.split_whitespace().collect();
        words.join(" ")
    }

    pub fn wishes(&mut self) -> Vec<Wish> {
        core::mem::take(&mut self.wishes)
    }

    pub fn give(&mut self, kind: Kind, address: &str, file: Option<&[u8]>) {
        let file = file.filter(|data| self.page.is_intact(address, data));
        if kind != Kind::Script {
            self.page.give(kind, address, file);
        }
        self.with_stage(|stage, now| stage.give(kind, address, file, now));
    }

    pub fn trust(&mut self, address: &str) {
        self.page.trust(address);
    }

    pub fn answer(&mut self, id: u32, cookies: &str, answer: Option<Answer>) {
        self.with_stage(|stage, now| stage.answered(id, cookies, answer, now));
    }

    fn most(&self, holder: Option<NodeId>) -> Point {
        let Some(shown) = &self.shown else {
            return (0.0, 0.0);
        };
        let drawn = &shown.drawn;
        let Some(holder) = holder else {
            if self.is_locked(drawn) {
                return (0.0, 0.0);
            }
            let reach = drawn.root.reach;
            return (
                (reach.0 - self.view.0).max(0.0),
                (reach.1 - self.view.1).max(0.0),
            );
        };
        let found = found(&drawn.root, &|fragment| {
            let held = &drawn.tree.boxes[fragment.id];
            held.source == Some(holder)
                && held.pseudo.is_none()
                && matches!(fragment.piece, Piece::Box)
        });
        let Some(fragment) = found else {
            return (0.0, 0.0);
        };
        let shape = &drawn.tree.boxes[fragment.id].style.shape;
        let room = |overflow: Overflow, reach: f32, size: f32, edges: f32| {
            if matches!(overflow, Overflow::Auto | Overflow::Scroll) {
                (reach - size + edges).max(0.0)
            } else {
                0.0
            }
        };
        let [_, right, bottom, _] = fragment.border;
        (
            room(shape.overflow_x, fragment.reach.0, fragment.size.0, right),
            room(shape.overflow_y, fragment.reach.1, fragment.size.1, bottom),
        )
    }

    fn is_locked(&self, drawn: &Drawn) -> bool {
        drawn.tree.boxes.iter().any(|found| {
            let is_top = found.source.is_some_and(|id| {
                self.page
                    .document
                    .element(id)
                    .is_some_and(|element| element.is("html") || element.is("body"))
            });
            is_top && found.style.shape.overflow_y == Overflow::Hidden
        })
    }

    fn place(&self, holder: Option<NodeId>) -> Point {
        match holder {
            None => self.scroll,
            Some(id) => self.scrolls.get(&id).copied().unwrap_or_default(),
        }
    }

    fn move_to(&mut self, holder: Option<NodeId>, at: Point) -> bool {
        let most = self.most(holder);
        let whole = |value: f32, most: f32| {
            pixels(nearest(value.clamp(0.0, most) * self.scale)) / self.scale
        };
        let to = (whole(at.0, most.0), whole(at.1, most.1));
        if to == self.place(holder) {
            return false;
        }
        match holder {
            None => self.scroll = to,
            Some(id) => {
                self.scrolls.insert(id, to);
                self.has_moved_inside = true;
            }
        }
        if let Some(stage) = &mut self.stage {
            stage.has_scrolled(holder);
        }
        true
    }

    fn named(&self, fragment: &str) -> Option<NodeId> {
        let name = address::plain(fragment);
        let document = &self.page.document;
        let has = |attribute: &str| {
            document.descendants(Document::ROOT).find(|id| {
                document
                    .element(*id)
                    .is_some_and(|element| element.attribute(attribute) == Some(&name))
            })
        };
        (!name.is_empty()).then(|| has("id").or_else(|| has("name")))?
    }

    fn reveal(&mut self, id: NodeId) {
        if let Some(top) = self.top(id) {
            self.move_to(None, (self.scroll.0, top));
        }
    }

    fn uncover(&mut self, id: NodeId) {
        if let Some(top) = self.top(id)
            && !(self.scroll.1..self.scroll.1 + self.view.1 * 0.8).contains(&top)
        {
            self.move_to(None, (self.scroll.0, top - self.view.1 * 0.3));
        }
    }

    pub fn resize(&mut self, size: (i32, i32)) {
        let old = self.below.bounds();
        if (old.width(), old.height()) == size {
            return;
        }
        let mut view = (pixels(size.0) / self.density, pixels(size.1) / self.density);
        self.scale = self.density;
        if view.0 < self.least_wide {
            self.scale *= view.0 / self.least_wide;
            view = (self.least_wide, view.1 * self.least_wide / view.0);
        }
        self.view = view;
        self.page.resize(view, self.scale);
        self.below = Canvas::new(size.0, size.1);
        self.page.touch();
        self.must_show_focus = true;
        self.with_stage(Stage::resized);
    }

    pub fn arrange(&mut self) {
        self.arrange_once();
        if !self.has_told_drawn {
            self.has_told_drawn = true;
            self.with_stage(Stage::has_drawn);
            self.arrange_once();
        }
        if self.with_stage(|stage, _| stage.watches()) == Some(true) {
            self.with_stage(Stage::watch);
            self.arrange_once();
        }
        self.arrange_frames();
        if self.page.family.depth == 0 {
            self.exchange();
        }
    }

    fn arrange_once(&mut self) {
        self.with_stage(|stage, _| stage.show_boards());
        self.has_moved_inside |= self.page.has_new_picture();
        let fragment = self.seeks.take();
        let sought = fragment.as_deref().and_then(|name| self.named(name));
        if sought.is_some() {
            self.page.situation.target = sought;
            self.page.touch();
        } else if self.stage.is_some() {
            self.seeks = fragment;
        }
        self.watch_frames();
        let drawn = self.page.drawn();
        for (kind, address) in self.page.wants() {
            self.wishes.push(Wish::Fetch { kind, address });
        }
        let is_known = |shown: &Shown| Rc::ptr_eq(&shown.drawn, &drawn);
        if self.shown.as_ref().is_some_and(is_known) {
            return;
        }
        self.shown = Some(Shown {
            drawn,
            at: (0, 0),
            above: Vec::new(),
            hits: Vec::new(),
            is_new: true,
        });
        self.move_to(None, self.scroll);
        if let Some(target) = sought {
            self.reveal(target);
        }
        if self.returns_to > 0.0 {
            self.move_to(None, (self.scroll.0, self.returns_to));
        }
        if core::mem::take(&mut self.must_show_focus)
            && let Some(focused) = self.page.situation.focused
        {
            self.uncover(focused);
        }
    }

    pub const fn set_time(&mut self, now: u64) {
        self.time = now;
    }

    pub fn tick(&mut self) {
        let is_frame = self.time.saturating_sub(self.framed) >= FRAME;
        if is_frame {
            self.framed = self.time;
        }
        self.with_stage(|stage, now| stage.tick(now, is_frame));
        self.tick_frames();
    }

    pub fn wakes_in(&mut self) -> Option<u64> {
        let frames = self.frames_wake_in();
        let own = self.own_wake_in();
        frames.into_iter().chain(own).min()
    }

    fn own_wake_in(&mut self) -> Option<u64> {
        let stage = self.stage.as_mut()?;
        let now = milliseconds(self.time) + self.ahead;
        let waits = stage.next_wake(now);
        if !stage.wants_frame() {
            return waits;
        }
        let since = self.time.saturating_sub(self.framed);
        let frame = FRAME.saturating_sub(since);
        Some(waits.map_or(frame, |wait| wait.min(frame)))
    }

    pub fn travel(&mut self, by: i32, address: &str, down: f32) {
        self.address = String::from(address);
        self.with_stage(|stage, _| stage.travelled(by));
        let fragment = address.split_once('#').map_or("", |(_, fragment)| fragment);
        self.page.situation.target = self.named(fragment);
        self.page.touch();
        self.move_to(None, (self.scroll.0, down));
    }

    pub fn logs(&mut self) -> Vec<String> {
        core::mem::take(&mut self.logs)
    }

    pub fn run(&mut self, source: &str) -> Option<String> {
        self.with_stage(|stage, now| stage.run(source, now))?
    }

    fn with_stage<T>(&mut self, work: impl FnOnce(&mut Stage, f64) -> T) -> Option<T> {
        let mut stage = self.enter_stage()?;
        let result = work(&mut stage, milliseconds(self.time) + self.ahead);
        self.leave_stage(stage);
        Some(result)
    }

    #[inline(never)]
    fn enter_stage(&mut self) -> Option<Box<Stage>> {
        let mut stage = self.stage.take()?;
        stage.swap(&mut self.page, &mut self.scroll, &mut self.scrolls);
        Some(stage)
    }

    #[inline(never)]
    fn leave_stage(&mut self, mut stage: Box<Stage>) {
        stage.swap(&mut self.page, &mut self.scroll, &mut self.scrolls);
        let mut made = Vec::new();
        for address in stage.wanted() {
            if let Some((_, file)) = self.page.files.get(&address).cloned() {
                made.push((address, file));
                continue;
            }
            self.wishes.push(Wish::Fetch {
                kind: Kind::Script,
                address: Rc::from(address),
            });
        }
        let actions = stage.actions();
        self.logs.extend(stage.logs());
        self.stage = Some(stage).filter(|stage| !stage.is_over());
        for action in actions {
            self.perform(action);
        }
        for (address, file) in made {
            self.give(Kind::Script, &address, Some(&file));
        }
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::Follow(id) => {
                let element = self.page.document.element(id);
                let target = element.and_then(|element| element.attribute("href"));
                let target = target.map(String::from);
                let aim = self.aim(id);
                self.follow(&target.unwrap_or_default(), &aim);
            }
            Action::Open(address) => self.wishes.push(Wish::Open(address)),
            Action::Leave(address) => self.leave_for(Wish::Open(address), &Aim::Outside),
            Action::Navigate(id, address) => self.go_elsewhere(id, address),
            Action::Submit(form, button) => self.send(form, button),
            Action::Focus(id) if self.is_tapping => {
                self.page.situation.shows_focus = true;
                self.show_typing(id);
            }
            Action::Focus(_) => {}
            Action::Blur => self.hide_typing(),
            Action::Write(id) => self.show_written(id),
            Action::Touch(id) => self.finish_tap(id),
            Action::Reveal(id) => {
                self.arrange_once();
                self.uncover(id);
            }
            Action::Scroll(holder, to) => {
                self.move_to(holder, to);
                self.has_moved_inside |= holder.is_some();
            }
            Action::Reload => self.wishes.push(Wish::Reload),
            Action::Go(by) => self.wishes.push(Wish::Go(by)),
            Action::Show(fragment) => self.show(&fragment),
            Action::Rename(address, is_new) => self.rename(address, is_new),
            Action::Ask(question) => self.wishes.push(Wish::Ask(question)),
            Action::Keep(place, packed) => self.wishes.push(Wish::Keep {
                is_session: place == 1,
                data: packed,
            }),
            Action::Cookie(text) => self.wishes.push(Wish::Cookie(text)),
        }
    }

    fn rename(&mut self, address: String, is_new: bool) {
        self.address.clone_from(&address);
        self.wishes.push(Wish::Rename { address, is_new });
    }

    fn show(&mut self, fragment: &str) {
        self.page.situation.target = self.named(fragment);
        self.page.touch();
        self.arrange_once();
        match self.page.situation.target {
            Some(id) => self.reveal(id),
            None if fragment.is_empty() || fragment == "top" => {
                self.move_to(None, (0.0, 0.0));
            }
            None => {}
        }
    }

    pub fn draw(&mut self, out: &mut Canvas) -> bool {
        self.arrange();
        self.draw_frames();
        let Some(mut shown) = self.shown.take() else {
            return false;
        };
        let is_new = core::mem::take(&mut shown.is_new);
        let at = (
            nearest(self.scroll.0 * self.scale),
            nearest(self.scroll.1 * self.scale),
        );
        if !is_new && !self.has_moved_inside && at == shown.at {
            self.shown = Some(shown);
            return false;
        }
        let painted = self
            .page
            .show(&shown.drawn, self.scroll, self.view.1, &self.scrolls);
        let whole = self.below.bounds();
        let down = at.1 - shown.at.1;
        let mut strip = whole;
        let is_slide = !is_new && !self.has_moved_inside && at.0 == shown.at.0;
        if is_slide && down.abs() < whole.height() {
            self.below.slide(down);
            if down > 0 {
                strip.top = whole.bottom - down;
            } else {
                strip.bottom = -down;
            }
        }
        self.has_moved_inside = false;
        let scene = |marks: Vec<Mark>| Scene {
            marks,
            ..Scene::default()
        };
        let setter = self.page.fonts.setter();
        self.below
            .paint(&scene(painted.below), setter, self.scale, strip);
        out.take(&self.below);
        let above = scene(painted.above);
        out.paint(&above, setter, self.scale, whole);
        shown.above = above.marks;
        shown.hits = painted.hits;
        shown.at = at;
        self.shown = Some(shown);
        true
    }

    fn touched(&self, at: Point) -> impl Iterator<Item = NodeId> {
        let shown = self.shown.iter();
        shown.flat_map(move |shown| {
            let hits = shown.hits.iter().rev();
            hits.filter(move |hit| hit.holds(at, self.scale))
                .filter_map(|hit| shown.drawn.tree.boxes[hit.id].source)
        })
    }

    fn up(&self, id: NodeId) -> impl Iterator<Item = (NodeId, &Element)> {
        let document = &self.page.document;
        document
            .shown_up(id)
            .filter_map(|id| Some((id, document.element(id)?)))
    }

    fn is_live(element: &Element) -> bool {
        element.is("a") && element.attribute("href").is_some()
            || [
                "button", "input", "textarea", "select", "label", "summary", "area",
            ]
            .iter()
            .any(|name| element.is(name))
    }

    fn live(&self, at: Point) -> Option<NodeId> {
        let top = self.touched(at).next()?;
        let mut up = self.up(top);
        up.find(|(_, element)| Self::is_live(element))
            .map(|(id, _)| id)
    }

    fn panning(&self, at: Point, holder: Option<NodeId>) -> Panning {
        let (Some(top), Some(shown)) = (self.touched(at).next(), self.shown.as_ref()) else {
            return Panning::ALL;
        };
        let mut allowed = Panning::ALL;
        for (id, _) in self.up(top) {
            if let Some(style) = shown.drawn.styles.of(id) {
                allowed = allowed.and(style.effects.touch_action);
            }
            if Some(id) == holder {
                break;
            }
        }
        allowed
    }

    fn scroller(&self, at: Point, by: Point) -> Option<NodeId> {
        let top = self.touched(at).next()?;
        let shown = self.shown.as_ref()?;
        let scrolls = |id: NodeId| {
            let mut boxes = shown.drawn.tree.boxes.iter();
            boxes.any(|found| found.source == Some(id) && hides(&found.style))
        };
        let goes =
            |place: f32, most: f32, by: f32| by < 0.0 && place > 0.0 || by > 0.0 && place < most;
        let holders: Vec<NodeId> = self.up(top).map(|(id, _)| id).collect();
        holders.into_iter().find(|id| {
            if !scrolls(*id) {
                return false;
            }
            let (most, place) = (self.most(Some(*id)), self.place(Some(*id)));
            if by.0.abs() > by.1.abs() {
                goes(place.0, most.0, by.0)
            } else {
                goes(place.1, most.1, by.1)
            }
        })
    }

    fn inside(&self, at: Point) -> Point {
        let wide = pixels(self.below.bounds().width()) / self.view.0;
        (at.0 / wide, at.1 / wide)
    }

    pub fn press(&mut self, at: Point, now: u64) {
        let at = self.inside(at);
        let was_gliding = self.glide.take().is_some();
        self.returns_to = 0.0;
        self.finger = Some(Finger {
            start: at,
            last: at,
            at: now,
            holder: None,
            has_moved: was_gliding,
            is_blocked: false,
            speed: (0.0, 0.0),
        });
        self.time = now;
        if !was_gliding && self.press_frame(at) {
            if let Some(finger) = &mut self.finger {
                finger.is_blocked = true;
            }
        } else if !was_gliding {
            self.tell(Touching::Starts, at, at);
        }
    }

    fn tell(&mut self, touching: Touching, at: Point, start: Point) {
        let told = self.with_stage(|stage, now| stage.touch(touching, at, start, now));
        if told == Some(false)
            && let Some(finger) = &mut self.finger
        {
            finger.is_blocked = true;
        }
    }

    pub fn drag(&mut self, at: Point, now: u64) {
        let at = self.inside(at);
        self.time = now;
        if self.drag_frame(at) {
            return;
        }
        if let Some(finger) = &self.finger {
            self.tell(Touching::Moves, at, finger.start);
        }
        let Some(mut finger) = self.finger.take() else {
            return;
        };
        if finger.is_blocked {
            finger.has_moved = true;
            finger.at = now;
            self.finger = Some(finger);
            return;
        }
        let far = (finger.start.0 - at.0, finger.start.1 - at.1);
        let limit = TAP_LIMIT * self.view.0 / pixels(self.below.bounds().width()) * 2.0;
        if !finger.has_moved && far.0.abs().max(far.1.abs()) > limit {
            finger.has_moved = true;
            finger.holder = self.scroller(finger.start, far);
            let allowed = self.panning(finger.start, finger.holder);
            let is_across = far.0.abs() > far.1.abs();
            finger.is_blocked = !if is_across {
                allowed.across
            } else {
                allowed.down
            };
        }
        if finger.has_moved && !finger.is_blocked {
            let by = (finger.last.0 - at.0, finger.last.1 - at.1);
            let place = self.place(finger.holder);
            self.move_to(finger.holder, (place.0 + by.0, place.1 + by.1));
            let wait = elapsed(finger.at, now).max(1.0);
            let mix = |old: f32, by: f32| old * 0.3 + by / wait * 0.7;
            finger.speed = (mix(finger.speed.0, by.0), mix(finger.speed.1, by.1));
            finger.last = at;
        }
        finger.at = now;
        self.finger = Some(finger);
    }

    pub fn lift(&mut self, now: u64) {
        self.time = now;
        if self.lift_frame() {
            return;
        }
        if let Some(finger) = &self.finger {
            self.tell(Touching::Ends, finger.last, finger.start);
        }
        let Some(finger) = self.finger.take().filter(|finger| !finger.is_blocked) else {
            return;
        };
        if !finger.has_moved {
            self.tap(finger.start);
        } else if elapsed(finger.at, now) < MOST_MILLISECONDS {
            self.glide = Some(Glide {
                holder: finger.holder,
                speed: finger.speed,
                at: now,
            });
        }
    }

    #[must_use]
    pub const fn is_held(&self) -> bool {
        self.finger.is_some()
    }

    pub const fn return_to(&mut self, down: f32) {
        self.returns_to = down;
    }

    #[must_use]
    pub const fn place_down(&self) -> f32 {
        self.scroll.1
    }

    pub fn go_to_top(&mut self) {
        self.glide = None;
        self.returns_to = 0.0;
        self.move_to(None, (self.scroll.0, 0.0));
    }

    pub fn leave(&mut self) {
        self.leave_frame();
        if let Some(finger) = self.finger.take() {
            self.tell(Touching::Breaks, finger.last, finger.start);
        }
    }

    #[must_use]
    pub fn is_gliding(&self) -> bool {
        self.glide.is_some() || self.has_gliding_frame()
    }

    pub fn glide(&mut self, now: u64) {
        self.glide_frames(now);
        let Some(mut glide) = self.glide.take() else {
            return;
        };
        let wait = elapsed(glide.at, now).min(MOST_MILLISECONDS);
        let place = self.place(glide.holder);
        let by = (glide.speed.0 * wait, glide.speed.1 * wait);
        let has_moved = self.move_to(glide.holder, (place.0 + by.0, place.1 + by.1));
        let kept = 1.0 - wait / (MILLISECONDS_TO_SLOW + wait);
        glide.speed = (glide.speed.0 * kept, glide.speed.1 * kept);
        glide.at = now;
        let is_fast = glide.speed.0.abs().max(glide.speed.1.abs()) > SLOWEST;
        if is_fast && (has_moved || wait <= 0.0 || by.0.abs().max(by.1.abs()) * self.scale < 1.0) {
            self.glide = Some(glide);
        }
    }

    pub fn tap(&mut self, at: Point) {
        let around = [0.0, -TAP_REACH, TAP_REACH];
        let mut places = around.iter().flat_map(|down| {
            around
                .iter()
                .map(move |across| (at.0 + across, at.1 + down))
        });
        let live = places.find_map(|place| self.live(place));
        self.is_tapping = true;
        self.tap_on(live, at);
        self.is_tapping = false;
    }

    fn tap_on(&mut self, live: Option<NodeId>, at: Point) {
        if self.stage.is_none() {
            match live {
                Some(id) => self.use_element(id),
                None => self.unfocus(),
            }
            return;
        }
        let touched = live.or_else(|| self.touched(at).next());
        let touched = touched.or_else(|| {
            let document = &self.page.document;
            let mut all = document.children(Document::ROOT);
            all.find(|id| document.element(*id).is_some())
        });
        let Some(id) = touched else {
            return;
        };
        if live.is_none() || live != self.page.situation.focused {
            self.unfocus();
        }
        let goes_on = self.with_stage(|stage, now| stage.click(id, at, now));
        if goes_on == Some(true)
            && let Some(live) = live
        {
            self.finish_tap(live);
        }
    }

    fn finish_tap(&mut self, id: NodeId) {
        let Some(element) = self.page.document.element(id) else {
            return;
        };
        if self.page.matcher().is_disabled(id, element) {
            return;
        }
        if element.is("select") {
            self.offer(id);
        } else if crate::scripts::is_typed(element) {
            self.focus(id);
        }
    }

    fn use_element(&mut self, id: NodeId) {
        let Some(element) = self.page.document.element(id).cloned() else {
            return;
        };
        if self.page.matcher().is_disabled(id, &element) {
            return;
        }
        if element.is("a") || element.is("area") {
            self.unfocus();
            let aim = self.aim(id);
            self.follow(element.attribute("href").unwrap_or_default(), &aim);
        } else if element.is("summary") {
            self.unfold(id);
        } else if element.is("label") {
            if let Some(control) = crate::forms::labelled(&self.page.document, id) {
                self.use_element(control);
            }
        } else if element.is("select") {
            self.unfocus();
            self.offer(id);
        } else if element.is("textarea") {
            self.focus(id);
        } else if element.is("button") {
            self.unfocus();
            match element.attribute("type").unwrap_or("submit") {
                "submit" => self.submit(id),
                "reset" => self.reset(id),
                _ => {}
            }
        } else {
            match input_kind(&element).as_str() {
                kind @ ("checkbox" | "radio") => {
                    let is_on = kind == "radio" || !self.page.is_checked(id);
                    self.page.check(id, is_on);
                    self.page.touch();
                }
                "submit" | "image" => self.submit(id),
                "reset" => self.reset(id),
                "button" | "file" | "range" | "hidden" | "color" => {}
                _ => self.focus(id),
            }
        }
    }

    fn follow(&mut self, target: &str, aim: &Aim) {
        let Some(address) = address::join(&self.page.address, target) else {
            return;
        };
        let (place, fragment) = address.split_once('#').unwrap_or((&address, ""));
        let here = self.address.split('#').next().unwrap_or_default();
        if *aim == Aim::Own && place == here && address.contains('#') {
            if self.stage.is_some() {
                self.with_stage(|stage, _| stage.move_inside(&address));
                return;
            }
            let fragment = String::from(fragment);
            if address != self.address {
                self.rename(address, true);
            }
            self.show(&fragment);
            return;
        }
        if !address.starts_with("javascript:") {
            self.leave_for(Wish::Open(address), aim);
        }
    }

    fn unfold(&mut self, id: NodeId) {
        let Some(details) = self.page.document.parent(id) else {
            return;
        };
        let name = self.page.document.name("open");
        if let Some(element) = self.page.document.element_mut(details)
            && element.is("details")
        {
            if element.attribute("open").is_some() {
                element.attributes.retain(|held| *held.name != *name);
            } else {
                element.attributes.push(crate::dom::Attribute {
                    space: crate::dom::AttributeSpace::None,
                    name,
                    value: Rc::from(""),
                });
            }
            self.page.touch();
        }
    }
}

fn found<'f>(fragment: &'f Fragment, is_it: &dyn Fn(&Fragment) -> bool) -> Option<&'f Fragment> {
    if is_it(fragment) {
        return Some(fragment);
    }
    let mut children = fragment.children.iter();
    children.find_map(|child| found(&child.fragment, is_it))
}

fn placed(fragment: &Fragment, at: Point, is_it: &dyn Fn(&Fragment) -> bool) -> Option<Point> {
    if is_it(fragment) {
        return Some(at);
    }
    fragment.children.iter().find_map(|child| {
        let at = (at.0 + child.at.0, at.1 + child.at.1);
        placed(&child.fragment, at, is_it)
    })
}
