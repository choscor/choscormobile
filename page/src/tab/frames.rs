use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_ui::{Canvas, Picture};

use super::{Opening, Tab, Wish, found, nearest, pixels, placed};
use crate::dom::NodeId;
use crate::family::{Family, Mail, Source, TOP};
use crate::layout::{Fragment, Point};
use crate::paint::Hit;

const MOST_FRAMES: usize = 8;
const FRAME_BYTES: usize = 8 << 20;
const FRAME_STEPS: u64 = 100_000_000;
const MOST_PIXELS: f32 = 2_000_000.0;
const MOST_ROUNDS: usize = 4;

pub struct Frame {
    node: NodeId,
    id: u32,
    asked: Source,
    source: Source,
    tab: Option<Box<Tab>>,
    canvas: Canvas,
    is_loading: bool,
}

pub struct Held {
    id: u32,
    hit: Hit,
    size: Point,
    edge: Point,
}

#[derive(Clone, Debug)]
pub struct Manner {
    pub is_dark: bool,
    pub language: String,
    pub zone_minutes: f64,
    pub seed: u64,
    pub secret: [u32; 8],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Aim {
    Own,
    Outside,
    Frame(NodeId),
}

impl Held {
    fn inside(&self, at: Point) -> Point {
        let (across, down) = self.hit.share(at);
        (
            across * self.size.0 - self.edge.0,
            down * self.size.1 - self.edge.1,
        )
    }
}

impl Tab {
    fn child(&mut self, id: u32) -> Option<&mut Self> {
        let mut frames = self.frames.iter_mut();
        frames.find(|frame| frame.id == id)?.tab.as_deref_mut()
    }

    fn fragment_of(&self, node: NodeId) -> Option<&Fragment> {
        let drawn = &self.shown.as_ref()?.drawn;
        found(&drawn.root, &|fragment| {
            let held = &drawn.tree.boxes[fragment.id];
            held.source == Some(node) && held.pseudo.is_none()
        })
    }

    fn frame_size(&self, node: NodeId) -> Point {
        let Some(fragment) = self.fragment_of(node) else {
            return (0.0, 0.0);
        };
        let edge = |one: usize, two: usize| {
            let edges = [&fragment.border, &fragment.padding];
            edges.map(|edge| edge[one] + edge[two]).iter().sum::<f32>()
        };
        (
            (fragment.size.0 - edge(1, 3)).max(0.0),
            (fragment.size.1 - edge(0, 2)).max(0.0),
        )
    }

    fn frame_pixels(&self, node: NodeId) -> ((i32, i32), f32) {
        let (width, height) = self.frame_size(node);
        let mut scale = self.scale;
        while width * height * scale * scale > MOST_PIXELS {
            scale *= 0.7;
        }
        ((nearest(width * scale), nearest(height * scale)), scale)
    }

    pub(super) fn watch_frames(&mut self) {
        let changes = self.page.document.changes();
        if self.frames_at == Some(changes) {
            return;
        }
        self.frames_at = Some(changes);
        let mut nodes = self.page.frames();
        nodes.truncate(MOST_FRAMES);
        let page = &mut self.page;
        self.frames.retain(|frame| {
            let is_kept = nodes.contains(&frame.node);
            if !is_kept {
                page.forget_board(frame.node);
            }
            is_kept
        });
        for node in nodes {
            let id = self.page.family.id_of(node);
            let source = self.page.frame_source(node);
            let known = self.frames.iter().position(|frame| frame.node == node);
            if known.is_some_and(|place| self.frames[place].asked == source) {
                continue;
            }
            let place = known.unwrap_or(self.frames.len());
            if known.is_none() {
                self.frames.push(Frame {
                    node,
                    id,
                    asked: Source::Nothing,
                    source: Source::Nothing,
                    tab: None,
                    canvas: Canvas::new(0, 0),
                    is_loading: false,
                });
            }
            self.frames[place].asked = source.clone();
            self.load_frame(place, source, None);
        }
        self.count_frames();
    }

    fn count_frames(&mut self) {
        self.page.family.is_waiting = self.frames.iter().any(|frame| frame.is_loading);
    }

    fn load_frame(&mut self, place: usize, source: Source, sending: Option<(String, Vec<u8>)>) {
        let frame = &mut self.frames[place];
        frame.is_loading = true;
        frame.source = source.clone();
        let (node, id) = (frame.node, frame.id);
        match source {
            Source::Nothing => frame.tab = None,
            Source::Written { text, is_strange } => {
                let family = self.page.child(node, None, is_strange);
                let manner = self.manner.clone();
                let opening = Opening {
                    address: "about:srcdoc",
                    file: text.as_bytes(),
                    charset: Some("utf-8"),
                    now: self.time,
                    unix: self.time.saturating_add_signed(nearest_time(self.ahead)),
                    seed: manner.seed.rotate_left(family.document),
                    secret: manner.secret.map(|word| word ^ family.document),
                    ..Opening::default()
                };
                self.start(place, opening, &family);
            }
            Source::At(address) => {
                let family = self.page.child(node, Some(TOP), false);
                self.wishes.push(Wish::Load {
                    frame: id,
                    speaker: self.page.family.speaker,
                    is_opaque: family.is_opaque(),
                    address,
                    sending,
                });
            }
        }
    }

    fn start(&mut self, place: usize, opening: Opening<'_>, family: &Family) {
        let node = self.frames[place].node;
        let (size, scale) = self.frame_pixels(node);
        let manner = self.manner.clone();
        let tab = Self::open(Opening {
            is_dark: manner.is_dark,
            language: &manner.language,
            zone_minutes: manner.zone_minutes,
            size,
            scale,
            most_bytes: FRAME_BYTES,
            most_steps: FRAME_STEPS,
            family: Some(family),
            ..opening
        });
        let frame = &mut self.frames[place];
        frame.canvas = Canvas::new(size.0, size.1);
        frame.tab = Some(Box::new(tab));
    }

    pub fn open_frame(&mut self, id: u32, document: u32, opening: Opening<'_>) -> bool {
        if let Some(place) = self.frames.iter().position(|frame| frame.id == id) {
            if !matches!(self.frames[place].source, Source::At(_)) {
                return true;
            }
            let node = self.frames[place].node;
            let family = self.page.child(node, Some(document), false);
            self.start(place, opening, &family);
            return true;
        }
        let mut children = self.frames.iter_mut();
        children.any(|frame| {
            let tab = frame.tab.as_deref_mut();
            tab.is_some_and(|tab| tab.open_frame(id, document, opening))
        })
    }

    pub fn at_document(&mut self, document: u32) -> Option<&mut Self> {
        if self.page.family.document == document {
            return Some(self);
        }
        let mut children = self.frames.iter_mut();
        children.find_map(|frame| frame.tab.as_deref_mut()?.at_document(document))
    }

    fn is_loaded(&mut self) -> bool {
        match &mut self.stage {
            Some(stage) => stage.is_complete(),
            None => !self.page.is_waiting(),
        }
    }

    pub(super) fn arrange_frames(&mut self) {
        let mut has_told = false;
        let mut place = 0;
        while place < self.frames.len() {
            let node = self.frames[place].node;
            let ((width, height), scale) = self.frame_pixels(node);
            let Some(mut tab) = self.frames[place].tab.take() else {
                if self.frames[place].is_loading && self.frames[place].source == Source::Nothing {
                    self.finish_frame(place);
                    has_told = true;
                }
                place += 1;
                continue;
            };
            let bounds = self.frames[place].canvas.bounds();
            if (bounds.width(), bounds.height()) != (width, height) {
                self.frames[place].canvas = Canvas::new(width, height);
                tab.density = scale;
                tab.resize((width, height));
            }
            tab.time = self.time;
            tab.arrange();
            let wishes = tab.wishes();
            self.logs.extend(tab.logs());
            let is_loaded = tab.is_loaded();
            let (document, speaker) = (tab.page.family.document, tab.page.family.speaker);
            let is_opaque = tab.page.family.is_opaque();
            let base = tab.page.address.clone();
            self.frames[place].tab = Some(tab);
            for wish in wishes {
                self.hear(place, (document, speaker, is_opaque), &base, wish);
            }
            if is_loaded && self.frames[place].is_loading && self.frames[place].tab.is_some() {
                self.finish_frame(place);
                has_told = true;
            }
            place += 1;
        }
        if has_told {
            self.arrange_once();
        }
    }

    pub fn fail_frame(&mut self, id: u32) {
        if let Some(place) = self.frames.iter().position(|frame| frame.id == id) {
            self.frames[place].tab = None;
            self.finish_frame(place);
            return;
        }
        for frame in &mut self.frames {
            if let Some(tab) = &mut frame.tab {
                tab.fail_frame(id);
            }
        }
    }

    fn finish_frame(&mut self, place: usize) {
        let frame = &mut self.frames[place];
        frame.is_loading = false;
        let node = frame.node;
        self.count_frames();
        self.with_stage(|stage, now| stage.frame_loaded(node, now));
    }

    fn hear(
        &mut self,
        place: usize,
        (document, speaker, is_opaque): (u32, u32, bool),
        base: &str,
        wish: Wish,
    ) {
        match wish {
            Wish::Inside { .. } | Wish::Load { .. } | Wish::Leave(_) | Wish::StopTyping => {
                self.wishes.push(wish);
            }
            Wish::Open(address) => self.navigate(place, &address, None),
            Wish::Send {
                address,
                kind,
                body,
            } => self.navigate(place, &address, Some((kind, body))),
            Wish::Reload => {
                let source = self.frames[place].source.clone();
                let source = match source {
                    Source::At(_) => Source::At(base.into()),
                    source => source,
                };
                self.load_frame(place, source, None);
                self.count_frames();
            }
            Wish::Rename { .. } | Wish::Go(_) => {}
            Wish::Type { .. } | Wish::Choose { .. } => {
                self.typing_in = Some(self.frames[place].id);
                self.wishes.push(wish);
            }
            Wish::Keep { .. } | Wish::Cookie(_) if is_opaque => {}
            wish => self.wishes.push(Wish::Inside {
                document,
                speaker,
                is_opaque,
                wish: Box::new(wish),
            }),
        }
    }

    fn navigate(&mut self, place: usize, address: &str, sending: Option<(String, Vec<u8>)>) {
        let source = match self.page.place_of(address) {
            Source::Written { text, .. } => Source::Written {
                text,
                is_strange: true,
            },
            source => source,
        };
        self.load_frame(place, source, sending);
        self.count_frames();
    }

    pub(super) fn aim(&self, id: NodeId) -> Aim {
        let document = &self.page.document;
        let target = document
            .element(id)
            .and_then(|element| element.attribute("target"));
        let target = target.unwrap_or_default().trim();
        if target.is_empty() || target.eq_ignore_ascii_case("_self") {
            return Aim::Own;
        }
        let named = self.frames.iter().find(|frame| {
            document
                .element(frame.node)
                .is_some_and(|element| element.attribute("name") == Some(target))
        });
        named.map_or(Aim::Outside, |frame| Aim::Frame(frame.node))
    }

    pub(super) fn leave_for(&mut self, wish: Wish, aim: &Aim) {
        if let Aim::Frame(node) = aim
            && let Some(place) = self.frames.iter().position(|frame| frame.node == *node)
        {
            match wish {
                Wish::Open(address) => self.navigate(place, &address, None),
                Wish::Send {
                    address,
                    kind,
                    body,
                } => self.navigate(place, &address, Some((kind, body))),
                _ => {}
            }
            return;
        }
        if *aim == Aim::Own || self.page.family.depth == 0 {
            self.wishes.push(wish);
        } else if self.is_tapping && self.page.family.freedom.leaves {
            self.wishes.push(Wish::Leave(Box::new(wish)));
        }
    }

    pub(super) fn go_elsewhere(&mut self, id: u32, address: String) {
        if let Some(place) = self.frames.iter().position(|frame| frame.id == id) {
            self.navigate(place, &address, None);
        } else if id == self.page.family.id {
            self.wishes.push(Wish::Open(address));
        } else if id == TOP || Some(id) == self.page.family.parent {
            self.leave_for(Wish::Open(address), &Aim::Outside);
        }
    }

    fn mail(&mut self, all: &mut Vec<Mail>) {
        all.extend(self.page.family.mail.drain(..));
        for frame in &mut self.frames {
            if let Some(tab) = &mut frame.tab {
                tab.mail(all);
            }
        }
    }

    fn deliver(&mut self, mail: &Mail) -> bool {
        if self.page.family.id == mail.to {
            if mail.wanted == "*" || mail.wanted == self.page.origin() {
                self.with_stage(|stage, now| stage.receive(mail, now));
            }
            return true;
        }
        let mut children = self.frames.iter_mut();
        children.any(|frame| {
            let tab = frame.tab.as_deref_mut();
            tab.is_some_and(|tab| tab.deliver(mail))
        })
    }

    pub(super) fn exchange(&mut self) {
        for _ in 0..MOST_ROUNDS {
            let mut all = Vec::new();
            self.mail(&mut all);
            if all.is_empty() {
                return;
            }
            for mail in &all {
                self.deliver(mail);
            }
            self.arrange_once();
            self.arrange_frames();
        }
    }

    pub(super) fn has_mail(&self) -> bool {
        let inside = |frame: &Frame| frame.tab.as_ref().is_some_and(|tab| tab.has_mail());
        !self.page.family.mail.is_empty() || self.frames.iter().any(inside)
    }

    pub(super) fn tick_frames(&mut self) {
        for frame in &mut self.frames {
            if let Some(tab) = &mut frame.tab {
                tab.time = self.time;
                tab.tick();
            }
        }
    }

    pub(super) fn frames_wake_in(&mut self) -> Option<u64> {
        if self.has_mail() {
            return Some(0);
        }
        let waits = self.frames.iter_mut();
        waits
            .filter_map(|frame| frame.tab.as_mut()?.wakes_in())
            .min()
    }

    pub(super) fn draw_frames(&mut self) {
        let mut has_shown = false;
        for place in 0..self.frames.len() {
            let node = self.frames[place].node;
            let height = self.frame_size(node).1;
            let is_near = self.top(node).is_some_and(|top| {
                top < self.scroll.1 + self.view.1 * 1.5
                    && top + height > self.scroll.1 - self.view.1 * 0.5
            });
            let frame = &mut self.frames[place];
            let Some(tab) = frame.tab.as_mut().filter(|_| is_near) else {
                continue;
            };
            if !frame.canvas.bounds().is_empty() && tab.draw(&mut frame.canvas) {
                let picture = Picture::live(&frame.canvas);
                self.page.show_board(node, picture);
                has_shown = true;
            }
        }
        if has_shown {
            self.arrange_once();
        }
    }

    pub(super) fn top(&self, id: NodeId) -> Option<f32> {
        let shown = self.shown.as_ref()?;
        let boxes = &shown.drawn.tree.boxes;
        let at = placed(&shown.drawn.root, (0.0, 0.0), &|fragment| {
            boxes[fragment.id].source == Some(id)
        });
        at.map(|(_, top)| top)
    }

    fn frame_at(&self, at: Point) -> Option<Held> {
        let shown = self.shown.as_ref()?;
        let mut hits = shown.hits.iter().rev();
        let hit = hits.find(|hit| hit.holds(at, self.scale))?;
        let node = shown.drawn.tree.boxes[hit.id].source?;
        let mut frames = self.frames.iter();
        let frame = frames.find(|frame| frame.node == node && frame.tab.is_some())?;
        let fragment = self.fragment_of(node)?;
        let edge = |side: usize| fragment.border[side] + fragment.padding[side];
        Some(Held {
            id: frame.id,
            hit: *hit,
            size: fragment.size,
            edge: (edge(3), edge(0)),
        })
    }

    pub(super) fn press_frame(&mut self, at: Point) -> bool {
        self.held = self.frame_at(at);
        self.pass_on(at, Self::press)
    }

    fn pass_on(&mut self, at: Point, work: impl FnOnce(&mut Self, Point, u64)) -> bool {
        let Some(held) = &self.held else {
            return false;
        };
        let (id, inside, time) = (held.id, held.inside(at), self.time);
        let Some(tab) = self.child(id) else {
            self.held = None;
            return false;
        };
        let wide = pixels(tab.below.bounds().width()) / tab.view.0;
        work(tab, (inside.0 * wide, inside.1 * wide), time);
        true
    }

    fn uses_drag(&self) -> bool {
        if let Some(held) = &self.held {
            let frame = self.frames.iter().find(|frame| frame.id == held.id);
            return frame
                .and_then(|frame| frame.tab.as_ref())
                .is_some_and(|tab| tab.uses_drag());
        }
        let Some(finger) = &self.finger else {
            return false;
        };
        let most = self.most(None);
        !finger.has_moved
            || finger.is_blocked
            || finger.holder.is_some()
            || most.0 > 0.0
            || most.1 > 0.0
    }

    pub(super) fn drag_frame(&mut self, at: Point) -> bool {
        if !self.pass_on(at, Self::drag) {
            return false;
        }
        if self.uses_drag() {
            return true;
        }
        self.leave_frame();
        if let Some(finger) = &mut self.finger {
            finger.is_blocked = false;
        }
        false
    }

    pub(super) fn lift_frame(&mut self) -> bool {
        let Some(held) = self.held.take() else {
            return false;
        };
        self.finger = None;
        self.unfocus_here();
        let time = self.time;
        if let Some(tab) = self.child(held.id) {
            tab.lift(time);
        }
        true
    }

    pub(super) fn leave_frame(&mut self) {
        if let Some(held) = self.held.take()
            && let Some(tab) = self.child(held.id)
        {
            tab.leave();
        }
    }

    pub(super) fn typing_child(&mut self) -> Option<&mut Self> {
        let id = self.typing_in?;
        self.child(id)
    }

    pub(super) fn glide_frames(&mut self, now: u64) {
        for frame in &mut self.frames {
            if let Some(tab) = &mut frame.tab {
                tab.glide(now);
            }
        }
    }

    pub(super) fn has_gliding_frame(&self) -> bool {
        let glides = |frame: &Frame| frame.tab.as_ref().is_some_and(|tab| tab.is_gliding());
        self.frames.iter().any(glides)
    }
}

#[expect(clippy::cast_possible_truncation)]
const fn nearest_time(ahead: f64) -> i64 {
    ahead as i64
}
