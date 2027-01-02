mod boards;
mod bytes;
mod classes;
mod collections;
mod copies;
mod customs;
mod documents;
mod elements;
mod events;
mod fields;
mod forms;
mod links;
mod loads;
mod markup;
mod names;
mod nodes;
mod observers;
mod pairs;
mod parcels;
mod places;
mod reflected;
mod relatives;
mod rules;
mod searches;
mod secrets;
mod shadows;
mod stage;
mod streams;
mod styles;
mod text;
mod timers;
mod timings;
mod watchers;
mod window;

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::atoms::Atom;
use choscormobile_script::heap::{Host, ObjectRef, Value};
use choscormobile_script::object::Kind;
use choscormobile_script::shape::Flags;
use choscormobile_script::{Call, Done, Engine, Thrown, numbers};

use crate::board::Track;
use crate::css::selectors::List;
use crate::dom::{Content, Document, Element, NodeId};
use crate::layout::Point;
use crate::page::{Drawn, Page};
use crate::paint::Scrolls;
use classes::Sort;
use loads::Load;
pub use loads::{Answer, Question};
use names::Names;
use observers::Watch;
pub use parcels::Parcel;
use places::Places;
use secrets::Secrets;
use stage::Loader;
use timers::Timer;
use watchers::Sight;

pub use stage::{Stage, Start, Touching, has_scripts, is_typed};
pub use window::base64;

const NODE: u32 = 1;
const OBJECT_STEPS: u64 = 50;
const LAYOUT_STEPS: u64 = 20_000;
const LAYOUT_STEPS_FOR_NODE: u64 = 600;
const NODE_BYTES: usize = 160;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Listeners,
    Children,
    ChildNodes,
    Style,
    Classes,
    Data,
    Attributes,
    Options,
    Returned,
    Extra,
    Registry,
}

const KEYS: usize = Key::Registry as usize + 1;

#[derive(Clone, Debug)]
pub enum Action {
    Follow(NodeId),
    Open(String),
    Leave(String),
    Navigate(u32, String),
    Submit(NodeId, NodeId),
    Focus(NodeId),
    Blur,
    Write(NodeId),
    Touch(NodeId),
    Reveal(NodeId),
    Scroll(Option<NodeId>, Point),
    Reload,
    Go(i32),
    Show(String),
    Rename(String, bool),
    Ask(Question),
    Keep(usize, Vec<u8>),
    Cookie(String),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ready {
    Loading,
    Interactive,
    Complete,
}

pub struct World {
    pub page: Page,
    pub address: String,
    pub scroll: Point,
    pub scrolls: Scrolls,
    pub actions: Vec<Action>,
    pub ready: Ready,
    pub now: f64,
    pub started: f64,
    pub logs: Vec<String>,
    language: String,
    wrappers: Vec<Option<ObjectRef>>,
    prototypes: Vec<ObjectRef>,
    keys: Vec<Atom>,
    lists: BTreeMap<Rc<str>, Option<List>>,
    found: BTreeMap<ObjectRef, (u64, Rc<[NodeId]>)>,
    names: Option<(u64, Names)>,
    places: Option<((u64, u64), Rc<Places>)>,
    timers: Vec<Timer>,
    last_timer: u32,
    timer_depth: u32,
    tasks: VecDeque<(ObjectRef, Value)>,
    loader: Loader,
    done_scripts: BTreeSet<NodeId>,
    made_scripts: BTreeSet<NodeId>,
    ordered_scripts: BTreeSet<NodeId>,
    pages: BTreeSet<NodeId>,
    nothing: Element,
    current_script: Option<NodeId>,
    observers: Vec<Watch>,
    sights: Vec<Sight>,
    watched: Option<(u64, u64, u64)>,
    loads: Vec<Load>,
    last_load: u32,
    secrets: Secrets,
    media: Vec<ObjectRef>,
    timings: Vec<ObjectRef>,
    clocks: Vec<ObjectRef>,
    face_waits: Vec<(ObjectRef, Value)>,
    selection: Option<ObjectRef>,
    customs: customs::Customs,
    slots: shadows::Slots,
    relatives: BTreeMap<u32, ObjectRef>,
    far_ports: BTreeMap<u32, (ObjectRef, u32)>,
    silenced: BTreeSet<(NodeId, String)>,
    boards: BTreeMap<NodeId, boards::Canvas>,
    tracks: BTreeMap<ObjectRef, Track>,
    dyes: BTreeMap<ObjectRef, boards::Dye>,
    picked: BTreeMap<NodeId, (usize, usize)>,
    typed: Option<(NodeId, String)>,
    touched: Option<NodeId>,
    scrolled: Vec<Option<NodeId>>,
    hears_touch: bool,
    is_reporting: bool,
    event: Value,
    name: String,
    entries: Vec<(String, Value)>,
    entry: usize,
    storage: [BTreeMap<String, String>; 2],
    has_stored: [bool; 2],
    cookies: Vec<String>,
    seen: Vec<u64>,
    bytes: usize,
    steps: u64,
    most_steps: u64,
}

impl Host for World {
    fn begin_sweep(&mut self, found: &mut Vec<Value>) {
        self.seen.clear();
        self.seen.resize(self.page.document.len().div_ceil(64), 0);
        self.bytes = self.board_bytes();
        found.extend(self.paints());
        for (promise, value) in &self.face_waits {
            found.extend([Value::Object(*promise), *value]);
        }
        self.keep_tree(Document::ROOT, found);
        let shadows = self.page.document.shadows.values();
        let sheets = shadows.flat_map(|shadow| shadow.sheets.iter().copied());
        let extra = self.loader.nodes().chain(self.page.adopted.iter().copied());
        let extra: Vec<NodeId> = extra
            .chain(self.observers.iter().map(|watch| watch.node))
            .chain(self.sights.iter().map(|sight| sight.node))
            .chain(self.current_script)
            .chain(self.customs.nodes())
            .chain(self.slots.changed.iter().copied())
            .chain(sheets)
            .chain(self.touched)
            .collect();
        for id in extra {
            self.keep_tree(self.page.document.top_of(id), found);
        }
        found.extend(self.prototypes.iter().map(|object| Value::Object(*object)));
        found.extend(
            self.observers
                .iter()
                .map(|watch| Value::Object(watch.observer)),
        );
        found.extend(self.sights.iter().map(|sight| Value::Object(sight.watcher)));
        found.extend(self.loads.iter().map(|load| Value::Object(load.target)));
        let timings = self.timings.iter().chain(&self.clocks);
        let timings = timings.chain(&self.media);
        found.extend(timings.map(|object| Value::Object(*object)));
        found.extend(self.selection.map(Value::Object));
        self.customs.values(found);
        let windows = self.relatives.values().copied();
        let ports = self.far_ports.values().map(|(port, _)| *port);
        found.extend(windows.chain(ports).map(Value::Object));
        found.extend(self.entries.iter().map(|(_, state)| *state));
        found.extend(self.loader.values());
        for (target, event) in &self.tasks {
            found.extend([Value::Object(*target), *event]);
        }
        for timer in &self.timers {
            found.push(timer.work);
            found.extend(&timer.values);
        }
    }

    fn reach(&mut self, id: u64, found: &mut Vec<Value>) {
        let mut at = NodeId::of_number(id);
        while !self.has_seen(at) {
            let Some(parent) = self.page.document.outward(at) else {
                self.keep_tree(at, found);
                return;
            };
            at = parent;
        }
    }

    fn end_sweep(&mut self, is_alive: &dyn Fn(ObjectRef) -> bool) -> usize {
        for wrapper in &mut self.wrappers {
            if wrapper.is_some_and(|wrapper| !is_alive(wrapper)) {
                *wrapper = None;
            }
        }
        let seen = core::mem::take(&mut self.seen);
        let has = |id: NodeId| {
            let place = id.index();
            seen.get(place / 64)
                .is_some_and(|word| word >> (place % 64) & 1 == 1)
        };
        self.page.document.keep_only(has);
        self.page.forget(&has);
        let page = &mut self.page;
        self.boards.retain(|id, _| {
            let is_kept = has(*id);
            if !is_kept {
                page.forget_board(*id);
            }
            is_kept
        });
        self.tracks.retain(|object, _| is_alive(*object));
        self.dyes.retain(|object, _| is_alive(*object));
        for scripts in [
            &mut self.done_scripts,
            &mut self.made_scripts,
            &mut self.ordered_scripts,
            &mut self.pages,
        ] {
            scripts.retain(|id| has(*id));
        }
        self.customs.forget(&has);
        self.slots.forget(&has);
        for shadow in self.page.document.shadows.values_mut() {
            for chosen in shadow.chosen.values_mut() {
                chosen.retain(|id| has(*id));
            }
        }
        self.silenced.retain(|(id, _)| has(*id));
        self.scrolls.retain(|id, _| has(*id));
        self.picked.retain(|id, _| has(*id));
        self.loader.loads.retain(|(id, _)| has(*id));
        self.scrolled.clear();
        self.found.clear();
        self.seen = seen;
        self.bytes
    }
}

impl World {
    fn has_seen(&self, id: NodeId) -> bool {
        let place = id.index();
        self.seen
            .get(place / 64)
            .is_none_or(|word| word >> (place % 64) & 1 == 1)
    }

    fn keep_tree(&mut self, root: NodeId, found: &mut Vec<Value>) {
        let mut waiting = Vec::from([root]);
        while let Some(root) = waiting.pop() {
            let mut next = Some(root);
            while let Some(id) = next {
                let place = id.index();
                if let Some(word) = self.seen.get_mut(place / 64) {
                    *word |= 1 << (place % 64);
                }
                self.bytes += NODE_BYTES;
                match &self.page.document.node(id).content {
                    Content::Element(element) => {
                        waiting.extend(element.contents.iter().chain(&element.shadow));
                        let sizes = element.attributes.iter().map(|held| held.value.len() + 48);
                        self.bytes += sizes.sum::<usize>();
                    }
                    Content::Text(text) | Content::Comment(text) => self.bytes += text.len(),
                    _ => {}
                }
                if let Some(Some(wrapper)) = self.wrappers.get(place) {
                    found.push(Value::Object(*wrapper));
                }
                next = self.page.document.following(id, root);
            }
        }
    }

    fn prototype(&self, sort: Sort) -> ObjectRef {
        self.prototypes[sort as usize]
    }

    fn key(&self, key: Key) -> Atom {
        self.keys[key as usize]
    }
}

fn world(engine: &mut Engine) -> &mut World {
    engine
        .host_mut::<World>()
        .expect("a page's engine always has its page")
}

fn page(engine: &mut Engine) -> &mut Page {
    &mut world(engine).page
}

fn drawn(engine: &mut Engine) -> Rc<Drawn> {
    let is_known = page(engine).is_arranged();
    let drawn = page(engine).drawn();
    if !is_known {
        let nodes = document(engine).descendants(Document::ROOT).count() as u64;
        engine.spend(LAYOUT_STEPS + nodes * LAYOUT_STEPS_FOR_NODE);
    }
    drawn
}

fn document(engine: &mut Engine) -> &mut Document {
    &mut world(engine).page.document
}

fn fail(engine: &mut Engine, name: &str, text: &str) -> Thrown {
    const CODES: [(&str, u32); 14] = [
        ("IndexSizeError", 1),
        ("HierarchyRequestError", 3),
        ("InvalidCharacterError", 5),
        ("NotFoundError", 8),
        ("NotSupportedError", 9),
        ("InUseAttributeError", 10),
        ("InvalidStateError", 11),
        ("SyntaxError", 12),
        ("NamespaceError", 14),
        ("SecurityError", 18),
        ("NetworkError", 19),
        ("AbortError", 20),
        ("QuotaExceededError", 22),
        ("DataCloneError", 25),
    ];
    let prototype = world(engine).prototype(Sort::DOMException);
    let text = engine.heap.str(text);
    let error = engine.error_from(prototype, Some(text));
    let code = CODES.iter().find(|(known, _)| *known == name);
    let code = code.map_or(0, |(_, code)| *code);
    let name = engine.heap.str(name);
    engine.add_value(error, "name", name, Flags::HIDDEN);
    engine.add_value(error, "code", Value::Number(code.into()), Flags::HIDDEN);
    Thrown::Value(Value::Object(error))
}

fn held(engine: &mut Engine, sort: Sort, values: Vec<Value>) -> ObjectRef {
    engine.spend(OBJECT_STEPS);
    let prototype = world(engine).prototype(sort);
    engine.keep(&values);
    engine.heap.count(values.len() * size_of::<Value>());
    engine
        .heap
        .plain(Some(prototype), Kind::Held(sort as u32 + 2, values))
}

fn named(engine: &mut Engine, sort: Sort, values: Vec<Value>) -> ObjectRef {
    let object = held(engine, sort, values);
    let kind = &mut engine.heap.object_mut(object).kind;
    if let Kind::Held(sort, values) = kind {
        *kind = Kind::Named(*sort, core::mem::take(values));
    }
    object
}

fn sort_of(engine: &Engine, object: ObjectRef) -> Option<Sort> {
    match &engine.heap.object(object).kind {
        Kind::Held(sort, _) | Kind::Named(sort, _) => classes::ALL.get(*sort as usize - 2).copied(),
        _ => None,
    }
}

fn inside(engine: &Engine, object: ObjectRef, place: usize) -> Value {
    match &engine.heap.object(object).kind {
        Kind::Held(_, values) | Kind::Named(_, values) => {
            values.get(place).copied().unwrap_or_default()
        }
        _ => Value::Undefined,
    }
}

fn set_inside(engine: &mut Engine, object: ObjectRef, place: usize, value: Value) {
    if let Some(slot) = engine
        .heap
        .object_mut(object)
        .held_mut()
        .and_then(|values| values.get_mut(place))
    {
        *slot = value;
    }
}

fn this_held(engine: &mut Engine, call: &Call, sort: Sort) -> Done<ObjectRef> {
    if let Value::Object(object) = call.this
        && sort_of(engine, object) == Some(sort)
    {
        return Ok(object);
    }
    Err(engine.wrong("Illegal invocation"))
}

fn wrapped(engine: &Engine, value: Value) -> Option<NodeId> {
    match engine.heap.object(value.object()?).kind {
        Kind::Host(NODE, id) => Some(NodeId::of_number(id)),
        _ => None,
    }
}

fn this_node(engine: &mut Engine, call: &Call) -> Done<NodeId> {
    match wrapped(engine, call.this) {
        Some(id) => Ok(id),
        None => Err(engine.wrong("Illegal invocation")),
    }
}

fn node_argument(engine: &mut Engine, call: &Call, place: usize) -> Done<NodeId> {
    let value = engine.argument(call, place);
    match wrapped(engine, value) {
        Some(id) => Ok(id),
        None => Err(engine.wrong("The argument is not a node")),
    }
}

fn node_or_null(engine: &mut Engine, call: &Call, place: usize) -> Done<Option<NodeId>> {
    if engine.argument(call, place).is_nothing() {
        return Ok(None);
    }
    node_argument(engine, call, place).map(Some)
}

fn text_of(engine: &mut Engine, value: Value) -> Done<String> {
    Ok(engine.letters(value)?.text())
}

fn text_argument(engine: &mut Engine, call: &Call, place: usize) -> Done<String> {
    if place >= call.count {
        let text = alloc::format!("{} argument required, but fewer are present", place + 1);
        return Err(engine.wrong(&text));
    }
    let value = engine.argument(call, place);
    text_of(engine, value)
}

fn number_argument(engine: &mut Engine, call: &Call, place: usize) -> Done<f64> {
    let value = engine.argument(call, place);
    let number = engine.to_number(value)?;
    Ok(if number.is_finite() { number } else { 0.0 })
}

fn bool_argument(engine: &Engine, call: &Call, place: usize) -> bool {
    engine.is_true(engine.argument(call, place))
}

fn string(engine: &mut Engine, text: &str) -> Value {
    engine.heap.str(text)
}

fn maybe_string(engine: &mut Engine, text: Option<&str>) -> Value {
    text.map_or(Value::Null, |text| engine.heap.str(text))
}

fn number(value: f32) -> Value {
    Value::Number(value.into())
}

fn count(value: usize) -> Value {
    Value::Number(numbers::from_usize(value))
}

#[expect(clippy::cast_possible_truncation)]
const fn narrow(value: f64) -> f32 {
    value as f32
}

fn option(engine: &mut Engine, options: Value, name: &str) -> Done<Value> {
    if !matches!(options, Value::Object(_)) {
        return Ok(Value::Undefined);
    }
    let name = engine.heap.atoms.intern(name);
    engine.get(options, name)
}

fn slot(engine: &mut Engine, object: ObjectRef, key: Key) -> Option<Value> {
    let key = world(engine).key(key);
    engine.slot_value(object, key)
}

fn set_slot(engine: &mut Engine, object: ObjectRef, key: Key, value: Value) {
    let key = world(engine).key(key);
    engine.define_value(object, key, value, Flags::HIDDEN).ok();
}

fn same_object(
    engine: &mut Engine,
    object: ObjectRef,
    key: Key,
    make: impl FnOnce(&mut Engine) -> ObjectRef,
) -> Value {
    if let Some(known) = slot(engine, object, key) {
        return known;
    }
    let fresh = Value::Object(make(engine));
    set_slot(engine, object, key, fresh);
    fresh
}

fn wrap(engine: &mut Engine, id: NodeId) -> Value {
    let world = world(engine);
    if let Some(Some(known)) = world.wrappers.get(id.index()) {
        let known = Value::Object(*known);
        engine.keep(&[known]);
        return known;
    }
    let sort = classes::sort_of_node(&world.page.document, id);
    let mut prototype = world.prototype(sort);
    if sort == Sort::HTMLFormElement || id == Document::ROOT {
        let number = Value::Number(numbers::from_u64(id.number()));
        let names = named(engine, sort, Vec::from([number]));
        prototype = names;
    }
    let wrapper = engine
        .heap
        .plain(Some(prototype), Kind::Host(NODE, id.number()));
    remember(engine, id, wrapper);
    Value::Object(wrapper)
}

fn remember(engine: &mut Engine, id: NodeId, wrapper: ObjectRef) {
    let wrappers = &mut world(engine).wrappers;
    if wrappers.len() <= id.index() {
        wrappers.resize(id.index() + 1, None);
    }
    wrappers[id.index()] = Some(wrapper);
}

fn maybe_wrap(engine: &mut Engine, id: Option<NodeId>) -> Value {
    id.map_or(Value::Null, |id| wrap(engine, id))
}

fn create(engine: &mut Engine, content: Content) -> NodeId {
    let bytes = match &content {
        Content::Text(text) | Content::Comment(text) => text.len(),
        _ => 0,
    };
    engine.heap.count(NODE_BYTES + bytes);
    let id = document(engine).create(content);
    wrap(engine, id);
    id
}

fn report(engine: &mut Engine, thrown: Thrown) -> Done<()> {
    match thrown {
        Thrown::Stop(stop) => Err(Thrown::Stop(stop)),
        Thrown::Value(value) | Thrown::Return(value) => events::report(engine, value),
    }
}

fn run(engine: &mut Engine, work: Value, this: Value, values: &[Value]) -> Done<()> {
    let kept = engine.heap.kept.len();
    let result = engine.call(work, this, values);
    if let Err(thrown) = result {
        report(engine, thrown)?;
    }
    engine.heap.kept.truncate(kept);
    Ok(())
}

fn finish_task(engine: &mut Engine) -> Done<()> {
    customs::run(engine)?;
    for _ in 0..1000 {
        engine.run_jobs()?;
        let has_told = observers::deliver(engine)? | shadows::tell_slots(engine)?;
        if !has_told && engine.jobs.is_empty() {
            break;
        }
    }
    let broken = core::mem::take(&mut engine.unhandled);
    for promise in broken {
        if let Some(reason) = engine.broken_reason(promise) {
            events::report_rejection(engine, promise, reason)?;
        }
    }
    Ok(())
}
