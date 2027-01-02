mod forms;
mod reading;

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{Canvas, Mark, Scene};

use crate::address;
use crate::css::conditions::Surroundings;
use crate::css::kinds::Overflow;
use crate::css::selectors::{Matcher, input_kind};
use crate::dom::{Document, Element, NodeId};
use crate::layout::{Fragment, Piece, Point, hides};
use crate::page::{Drawn, Kind, Page};
use crate::paint::{Hit, Scrolls};

pub use reading::read;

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
    Choose {
        options: Vec<String>,
        chosen: usize,
    },
}

struct Finger {
    start: Point,
    last: Point,
    at: u64,
    holder: Option<NodeId>,
    has_moved: bool,
    speed: Point,
}

struct Glide {
    holder: Option<NodeId>,
    speed: Point,
    at: u64,
}

struct Shown {
    drawn: Drawn,
    at: (i32, i32),
    above: Vec<Mark>,
    hits: Vec<Hit>,
    is_new: bool,
}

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
    is_stale: bool,
    must_show_focus: bool,
    density: f32,
    least_wide: f32,
    returns_to: f32,
    has_moved_inside: bool,
}

#[expect(clippy::cast_precision_loss)]
const fn pixels(value: i32) -> f32 {
    value as f32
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
    pub fn open(
        address: &str,
        file: &[u8],
        charset: Option<&str>,
        size: (i32, i32),
        scale: f32,
        is_dark: bool,
    ) -> Self {
        let text = read(file, charset);
        let density = scale;
        let mut view = (pixels(size.0) / scale, pixels(size.1) / scale);
        let mut scale = scale;
        let around = |view: Point, density: f32| Surroundings {
            view,
            density,
            is_dark,
            runs_scripts: false,
            ..Surroundings::default()
        };
        let document = crate::html::parse(&text, false);
        let least_wide = if is_made_for_phones(&document) {
            0.0
        } else {
            WIDE_PAGE
        };
        if view.0 < least_wide {
            scale *= view.0 / least_wide;
            view = (least_wide, view.1 * least_wide / view.0);
        }
        let mut tab = Self {
            page: Page::of(address, document, around(view, scale)),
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
            is_stale: true,
            must_show_focus: false,
            density,
            least_wide,
            returns_to: 0.0,
            has_moved_inside: false,
        };
        if let Some((_, fragment)) = address.split_once('#') {
            tab.page.situation.target = tab.named(fragment);
        }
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
        self.page.give(kind, address, file);
        self.is_stale = true;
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

    fn top(&self, id: NodeId) -> Option<f32> {
        let shown = self.shown.as_ref()?;
        let boxes = &shown.drawn.tree.boxes;
        let at = placed(&shown.drawn.root, (0.0, 0.0), &|fragment| {
            boxes[fragment.id].source == Some(id)
        });
        at.map(|(_, top)| top)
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
        self.is_stale = true;
        self.must_show_focus = true;
    }

    pub fn arrange(&mut self) {
        if self.is_stale || self.shown.is_none() {
            let first = self.shown.is_none();
            self.is_stale = false;
            let drawn = self.page.arrange();
            for (kind, address) in self.page.wants() {
                self.wishes.push(Wish::Fetch { kind, address });
            }
            self.shown = Some(Shown {
                drawn,
                at: (0, 0),
                above: Vec::new(),
                hits: Vec::new(),
                is_new: true,
            });
            self.move_to(None, self.scroll);
            if first && let Some(target) = self.page.situation.target {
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
    }

    pub fn draw(&mut self, out: &mut Canvas) -> bool {
        self.arrange();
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
        core::iter::successors(Some(id), |at| document.parent(*at))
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
            speed: (0.0, 0.0),
        });
    }

    pub fn drag(&mut self, at: Point, now: u64) {
        let at = self.inside(at);
        let Some(mut finger) = self.finger.take() else {
            return;
        };
        let far = (finger.start.0 - at.0, finger.start.1 - at.1);
        let limit = TAP_LIMIT * self.view.0 / pixels(self.below.bounds().width()) * 2.0;
        if !finger.has_moved && far.0.abs().max(far.1.abs()) > limit {
            finger.has_moved = true;
            finger.holder = self.scroller(finger.start, far);
        }
        if finger.has_moved {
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
        let Some(finger) = self.finger.take() else {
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

    pub const fn leave(&mut self) {
        self.finger = None;
    }

    #[must_use]
    pub const fn is_gliding(&self) -> bool {
        self.glide.is_some()
    }

    pub fn glide(&mut self, now: u64) {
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
        match live {
            Some(id) => self.use_element(id),
            None => self.unfocus(),
        }
    }

    fn use_element(&mut self, id: NodeId) {
        let Some(element) = self.page.document.element(id).cloned() else {
            return;
        };
        let matcher = Matcher {
            document: &self.page.document,
            situation: &self.page.situation,
        };
        if matcher.is_disabled(id, &element) {
            return;
        }
        if element.is("a") || element.is("area") {
            self.unfocus();
            self.follow(element.attribute("href").unwrap_or_default());
        } else if element.is("summary") {
            self.unfold(id);
        } else if element.is("label") {
            if let Some(control) = self.labelled(id, &element) {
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
                "checkbox" | "radio" => self.check(id, &element),
                "submit" | "image" => self.submit(id),
                "reset" => self.reset(id),
                "button" | "file" | "range" | "hidden" | "color" => {}
                _ => self.focus(id),
            }
        }
    }

    fn follow(&mut self, target: &str) {
        let Some(address) = address::join(&self.page.address, target) else {
            return;
        };
        let (place, fragment) = address.split_once('#').unwrap_or((&address, ""));
        let here = self.address.split('#').next().unwrap_or_default();
        if place == here && address.contains('#') {
            self.page.situation.target = self.named(fragment);
            match self.page.situation.target {
                Some(id) => self.reveal(id),
                None => {
                    self.move_to(None, (0.0, 0.0));
                }
            }
            self.is_stale = true;
            return;
        }
        if !address.starts_with("javascript:") {
            self.wishes.push(Wish::Open(address));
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
            self.is_stale = true;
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
