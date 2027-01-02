use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::shape::Flags;
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method, numbers};

use super::classes::Sort;
use super::{
    Action, Key, World, document, elements, events, fail, held, inside, maybe_string, named,
    node_argument, number, number_argument, page, places, same_object, string, styles,
    text_argument, text_of, this_held, this_node, timers, world, wrap,
};
use crate::address::{Parts, join};
use crate::css::conditions;
use crate::css::shorthands;
use crate::css::tokens::Cursor;
use crate::dom::{Content, Document, NodeId, Space};

const AGENT: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
const MOST_STORED: usize = 256 << 10;

#[expect(clippy::unnecessary_wraps)]
const fn own(engine: &mut Engine, _: &Call) -> Done<Value> {
    Ok(Value::Object(engine.global))
}

#[expect(clippy::unnecessary_wraps)]
const fn nothing(_: &mut Engine, _: &Call) -> Done<Value> {
    Ok(Value::Undefined)
}

pub static WINDOW: &[Native] = &[
    method("get window", 0, own),
    method("get self", 0, own),
    method("get frames", 0, own),
    method("get top", 0, |e, _| {
        Ok(super::relatives::window_of(e, crate::family::TOP))
    }),
    method("get parent", 0, |e, _| Ok(super::relatives::parent(e))),
    method("get opener", 0, |_, _| Ok(Value::Null)),
    method("get event", 0, |e, _| Ok(world(e).event)),
    method("get frameElement", 0, |_, _| Ok(Value::Null)),
    method("get length", 0, |e, _| {
        let count = page(e).frames().len();
        Ok(Value::Number(numbers::from_usize(count)))
    }),
    method("get closed", 0, |_, _| Ok(Value::Bool(false))),
    method("get customElements", 0, |e, _| {
        let global = e.global;
        Ok(same_object(e, global, Key::Registry, |e| {
            held(e, Sort::CustomElementRegistry, Vec::new())
        }))
    }),
    method("get document", 0, |e, _| Ok(wrap(e, Document::ROOT))),
    method("get innerWidth", 0, |e, _| Ok(number(page(e).view().0))),
    method("get innerHeight", 0, |e, _| Ok(number(page(e).view().1))),
    method("get outerWidth", 0, |e, _| Ok(number(page(e).view().0))),
    method("get outerHeight", 0, |e, _| Ok(number(page(e).view().1))),
    method("get screenX", 0, |_, _| Ok(Value::Number(0.0))),
    method("get screenY", 0, |_, _| Ok(Value::Number(0.0))),
    method("get screenLeft", 0, |_, _| Ok(Value::Number(0.0))),
    method("get screenTop", 0, |_, _| Ok(Value::Number(0.0))),
    method("get devicePixelRatio", 0, |e, _| {
        Ok(number(page(e).around().density))
    }),
    method("get scrollX", 0, |e, _| Ok(number(world(e).scroll.0))),
    method("get scrollY", 0, |e, _| Ok(number(world(e).scroll.1))),
    method("get pageXOffset", 0, |e, _| Ok(number(world(e).scroll.0))),
    method("get pageYOffset", 0, |e, _| Ok(number(world(e).scroll.1))),
    method("scroll", 0, |e, c| scroll(e, c, false)),
    method("scrollTo", 0, |e, c| scroll(e, c, false)),
    method("scrollBy", 0, |e, c| scroll(e, c, true)),
    method("get origin", 0, |e, _| {
        let origin = page(e).origin();
        Ok(string(e, &origin))
    }),
    method("get isSecureContext", 0, |e, _| {
        Ok(Value::Bool(world(e).address.starts_with("https:")))
    }),
    method("get crossOriginIsolated", 0, |_, _| Ok(Value::Bool(false))),
    method("setTimeout", 1, |e, c| timers::add_from(e, c, false)),
    method("setInterval", 1, |e, c| timers::add_from(e, c, true)),
    method("clearTimeout", 0, clear),
    method("clearInterval", 0, clear),
    method("requestAnimationFrame", 1, |e, c| {
        let work = e.argument(c, 0);
        let work = e.callable(work)?;
        let id = timers::add_frame(e, work);
        Ok(Value::Number(id.into()))
    }),
    method("cancelAnimationFrame", 1, clear),
    method("requestIdleCallback", 1, |e, c| {
        let work = e.argument(c, 0);
        let work = e.callable(work)?;
        let deadline = e.new_object();
        let left = Value::Object(e.native(&TIME_LEFT, &[]));
        e.put(deadline, "timeRemaining", left)?;
        e.put(deadline, "didTimeout", Value::Bool(false))?;
        let id = timers::add(e, work, Vec::from([Value::Object(deadline)]), 1.0, false);
        Ok(Value::Number(id.into()))
    }),
    method("cancelIdleCallback", 1, clear),
    method("queueMicrotask", 1, |e, c| {
        let work = e.argument(c, 0);
        let work = e.callable(work)?;
        let promise = e.new_promise();
        e.resolve(promise, Value::Undefined)?;
        let work = Value::Object(e.native(&RUN_QUIETLY, &[work]));
        e.then(promise, work, Value::Undefined);
        Ok(Value::Undefined)
    }),
    method("reportError", 1, |e, c| {
        let value = e.argument(c, 0);
        events::report(e, value)?;
        Ok(Value::Undefined)
    }),
    method("getComputedStyle", 1, |e, c| {
        let id = node_argument(e, c, 0)?;
        let part = e.argument(c, 1);
        Ok(styles::computed(e, id, part))
    }),
    method("matchMedia", 1, |e, c| {
        let media = text_argument(e, c, 0)?;
        let does = conditions::media(Cursor::new(&media), page(e).around());
        let media = string(e, media.trim());
        let values = Vec::from([media, Value::Bool(does)]);
        let made = held(e, Sort::MediaQueryList, values);
        world(e).media.push(made);
        Ok(Value::Object(made))
    }),
    method("getSelection", 0, |e, _| Ok(super::documents::selection(e))),
    method("alert", 0, |e, c| {
        let value = e.argument(c, 0);
        let text = text_of(e, value)?;
        world(e).logs.push(format!("alert: {text}"));
        Ok(Value::Undefined)
    }),
    method("confirm", 0, |_, _| Ok(Value::Bool(false))),
    method("prompt", 0, |_, _| Ok(Value::Null)),
    method("print", 0, nothing),
    method("stop", 0, nothing),
    method("focus", 0, nothing),
    method("blur", 0, nothing),
    method("close", 0, nothing),
    method("moveTo", 0, nothing),
    method("resizeTo", 0, nothing),
    method("open", 0, |e, c| {
        if c.count > 0 {
            let target = text_argument(e, c, 0)?;
            if page(e).family.depth > 0 {
                let base = page(e).address.clone();
                let address = join(&base, &target);
                let leaving = address.map(Action::Leave);
                world(e).actions.extend(leaving);
            } else {
                go(e, &target)?;
            }
        }
        Ok(Value::Null)
    }),
    method("postMessage", 1, |e, c| {
        let origin = page(e).origin();
        let origin = string(e, &origin);
        let window = e.global;
        super::copies::post(e, window, c, [origin, Value::Object(window)])?;
        Ok(Value::Undefined)
    }),
    method("atob", 1, |e, c| {
        let text = text_argument(e, c, 0)?;
        let plain: String = text
            .chars()
            .filter(|letter| !letter.is_ascii_whitespace())
            .collect();
        let has_wrong = plain.contains(['-', '_']) || plain.trim_end_matches('=').len() % 4 == 1;
        let bytes = crate::page::data_of(&format!("x;base64,{}", plain.replace('%', "!")));
        match bytes.filter(|_| !has_wrong) {
            Some(bytes) => {
                let text = choscormobile_script::letters::Letters::narrow(&bytes);
                Ok(e.heap.text(text))
            }
            None => Err(fail(e, "InvalidCharacterError", "This is not base64")),
        }
    }),
    method("btoa", 1, |e, c| {
        let value = e.argument(c, 0);
        let letters = e.letters(value)?;
        let bytes: Result<Vec<u8>, _> = letters.units().map(u8::try_from).collect();
        let Ok(bytes) = bytes else {
            return Err(fail(e, "InvalidCharacterError", "A letter is past U+00FF"));
        };
        let text = base64(&bytes);
        Ok(string(e, &text))
    }),
    method("get name", 0, |e, _| {
        let name = world(e).name.clone();
        Ok(string(e, &name))
    }),
    method("set name", 1, |e, c| {
        world(e).name = text_argument(e, c, 0)?;
        Ok(Value::Undefined)
    }),
];

pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for part in bytes.chunks(3) {
        let at = |place: usize| u32::from(part.get(place).copied().unwrap_or(0));
        let whole = at(0) << 16 | at(1) << 8 | at(2);
        for place in 0..4 {
            let digit = whole >> (18 - 6 * place) & 63;
            out.push(if place > part.len() {
                '='
            } else {
                char::from(LETTERS[digit as usize])
            });
        }
    }
    out
}

static TIME_LEFT: Native = method("timeRemaining", 0, |_, _| Ok(Value::Number(10.0)));

static RUN_QUIETLY: Native = method("", 0, |e, c| {
    let work = e.data(c, 0);
    super::run(e, work, Value::Undefined, &[])?;
    Ok(Value::Undefined)
});

fn clear(engine: &mut Engine, call: &Call) -> Done<Value> {
    if call.count > 0 {
        let id = number_argument(engine, call, 0)?;
        timers::remove(engine, id);
    }
    Ok(Value::Undefined)
}

fn scroll(engine: &mut Engine, call: &Call, adds: bool) -> Done<Value> {
    let now = world(engine).scroll;
    let base = if adds { (0.0, 0.0) } else { now };
    let to = places::scroll_arguments(engine, call, base)?;
    let to = if adds {
        (now.0 + to.0, now.1 + to.1)
    } else {
        to
    };
    places::scroll_to(engine, None, to);
    Ok(Value::Undefined)
}

fn go(engine: &mut Engine, target: &str) -> Done<()> {
    let base = page(engine).address.clone();
    let Some(address) = join(&base, target) else {
        return Err(fail(engine, "SyntaxError", "This is not an address"));
    };
    let source = address.get(..11).filter(|start| *start == "javascript:");
    if source.is_some() || address.starts_with("data:") {
        return Ok(());
    }
    let here = world(engine).address.split('#').next().unwrap_or_default();
    if here == address.split('#').next().unwrap_or_default() && address.contains('#') {
        move_inside(engine, &address);
        return Ok(());
    }
    world(engine).actions.push(Action::Open(address));
    Ok(())
}

pub fn move_inside(engine: &mut Engine, address: &str) {
    let world = world(engine);
    let fragment = address.split_once('#').map_or("", |(_, fragment)| fragment);
    if world.address != address {
        let old = core::mem::replace(&mut world.address, address.into());
        world.entries.truncate(world.entry + 1);
        world.entries.push((address.into(), Value::Null));
        world.entry = world.entries.len() - 1;
        world.actions.push(Action::Rename(address.into(), true));
        tell_moved(engine, &old, address);
    }
    super::world(engine)
        .actions
        .push(Action::Show(fragment.into()));
}

fn tell_moved(engine: &mut Engine, old: &str, new: &str) {
    let given = [
        ("oldURL", string(engine, old)),
        ("newURL", string(engine, new)),
    ];
    let window = engine.global;
    timers::later_event(engine, window, Sort::HashChangeEvent, "hashchange", &given);
}

fn link_part(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let id = this_node(engine, call)?;
    let parts = link_parts(engine, id);
    let other = if name == "protocol" { ":" } else { "" };
    let text = parts.map_or_else(|| other.into(), |parts| parts.part(name));
    Ok(string(engine, &text))
}

fn link_parts(engine: &mut Engine, id: NodeId) -> Option<Parts> {
    let value = elements::attribute(engine, id, "href")?;
    let whole = join(&page(engine).address, &value)?;
    Some(Parts::of(&whole))
}

fn set_link(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let id = this_node(engine, call)?;
    let value = text_argument(engine, call, 0)?;
    if let Some(mut parts) = link_parts(engine, id) {
        parts.set_part(name, &value);
        elements::set(engine, id, "href", Some(&parts.whole()))?;
    }
    Ok(Value::Undefined)
}

macro_rules! parted {
    ($get:ident $set:ident: $($name:literal)*) => {
        &[$(
            method(concat!("get ", $name), 0, |e, c| $get(e, c, $name)),
            method(concat!("set ", $name), 1, |e, c| $set(e, c, $name)),
        )*]
    };
}

pub(super) use parted;

pub static LINK_PARTS: &[Native] = parted!(link_part set_link: "protocol" "username" "password" "host" "hostname" "port" "pathname" "search" "hash");

pub static LINK: &[Native] = &[
    method("get origin", 0, |e, c| link_part(e, c, "origin")),
    method("toString", 0, |e, c| link_part(e, c, "href")),
];

#[expect(clippy::unnecessary_wraps)]
fn place_part(engine: &mut Engine, _: &Call, name: &str) -> Done<Value> {
    let text = Parts::of(&world(engine).address).part(name);
    Ok(string(engine, &text))
}

fn set_place(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let value = text_argument(engine, call, 0)?;
    let mut parts = Parts::of(&world(engine).address);
    parts.set_part(name, &value);
    let mut whole = parts.whole();
    if name == "hash" && !whole.contains('#') {
        whole.push('#');
    }
    go(engine, &whole)?;
    Ok(Value::Undefined)
}

pub static LOCATION_PARTS: &[Native] =
    parted!(place_part set_place: "protocol" "host" "hostname" "port" "pathname" "search" "hash");

pub static LOCATION: &[Native] = &[
    method("get href", 0, |e, c| place_part(e, c, "href")),
    method("set href", 1, |e, c| {
        let target = text_argument(e, c, 0)?;
        go(e, &target)?;
        Ok(Value::Undefined)
    }),
    method("get origin", 0, |e, c| place_part(e, c, "origin")),
    method("toString", 0, |e, c| place_part(e, c, "href")),
    method("assign", 1, |e, c| {
        let target = text_argument(e, c, 0)?;
        go(e, &target)?;
        Ok(Value::Undefined)
    }),
    method("replace", 1, |e, c| {
        let target = text_argument(e, c, 0)?;
        go(e, &target)?;
        Ok(Value::Undefined)
    }),
    method("reload", 0, |e, _| {
        world(e).actions.push(Action::Reload);
        Ok(Value::Undefined)
    }),
    method("get ancestorOrigins", 0, |e, _| Ok(e.array(Vec::new()))),
];

fn set_state(engine: &mut Engine, call: &Call, is_new: bool) -> Done<Value> {
    let state = engine.argument(call, 0);
    let target = engine.argument(call, 2);
    if !target.is_nothing() {
        let target = text_of(engine, target)?;
        let base = page(engine).address.clone();
        let old = Parts::of(&world(engine).address);
        let new = join(&base, &target).filter(|new| Parts::of(new).origin() == old.origin());
        let Some(new) = new else {
            return Err(fail(engine, "SecurityError", "This is another site"));
        };
        world(engine).page.moved(&new);
        world(engine).address = new;
    }
    let world = world(engine);
    let entry = (world.address.clone(), state);
    if is_new {
        world.entries.truncate(world.entry + 1);
        world.entries.push(entry);
        world.entry = world.entries.len() - 1;
    } else if let Some(known) = world.entries.get_mut(world.entry) {
        *known = entry;
    }
    let address = world.address.clone();
    world.actions.push(Action::Rename(address, is_new));
    Ok(Value::Undefined)
}

pub fn travelled(engine: &mut Engine, by: i32) {
    let world = world(engine);
    let place = i32::try_from(world.entry).unwrap_or(0).saturating_add(by);
    let found = usize::try_from(place).ok();
    let entry = found.and_then(|place| Some((place, world.entries.get(place)?.clone())));
    let Some((place, (address, state))) = entry else {
        return;
    };
    world.entry = place;
    let old = core::mem::replace(&mut world.address, address.clone());
    world.page.moved(&address);
    let window = engine.global;
    timers::later_event(
        engine,
        window,
        Sort::PopStateEvent,
        "popstate",
        &[("state", state)],
    );
    let plain = |text: &str| String::from(text.split('#').next().unwrap_or_default());
    if plain(&old) == plain(&address) && old != address {
        tell_moved(engine, &old, &address);
    }
}

fn travel(engine: &mut Engine, by: i32) {
    let action = if by == 0 {
        Action::Reload
    } else {
        Action::Go(by)
    };
    world(engine).actions.push(action);
}

pub static HISTORY: &[Native] = &[
    method("get length", 0, |e, _| {
        Ok(super::count(world(e).entries.len()))
    }),
    method("get state", 0, |e, _| {
        let world = world(e);
        Ok(world
            .entries
            .get(world.entry)
            .map_or(Value::Null, |(_, state)| *state))
    }),
    method("get scrollRestoration", 0, |e, _| Ok(string(e, "auto"))),
    method("set scrollRestoration", 1, nothing),
    method("pushState", 2, |e, c| set_state(e, c, true)),
    method("replaceState", 2, |e, c| set_state(e, c, false)),
    method("go", 0, |e, c| {
        let by = if c.count == 0 {
            0.0
        } else {
            number_argument(e, c, 0)?
        };
        travel(e, numbers::to_i32(by));
        Ok(Value::Undefined)
    }),
    method("back", 0, |e, _| {
        travel(e, -1);
        Ok(Value::Undefined)
    }),
    method("forward", 0, |e, _| {
        travel(e, 1);
        Ok(Value::Undefined)
    }),
];

fn language(engine: &mut Engine) -> Value {
    let language = world(engine).language.clone();
    string(engine, &language)
}

pub static NAVIGATOR: &[Native] = &[
    method("get userAgent", 0, |e, _| Ok(string(e, AGENT))),
    method("get appVersion", 0, |e, _| {
        Ok(string(e, AGENT.strip_prefix("Mozilla/").unwrap_or(AGENT)))
    }),
    method("get appName", 0, |e, _| Ok(string(e, "Netscape"))),
    method("get appCodeName", 0, |e, _| Ok(string(e, "Mozilla"))),
    method("get product", 0, |e, _| Ok(string(e, "Gecko"))),
    method("get productSub", 0, |e, _| Ok(string(e, "20030107"))),
    method("get vendor", 0, |e, _| Ok(string(e, ""))),
    method("get platform", 0, |e, _| Ok(string(e, "Linux armv81"))),
    method("get language", 0, |e, _| Ok(language(e))),
    method("get languages", 0, |e, _| {
        let language = language(e);
        let list = e.array(Vec::from([language]));
        if let Value::Object(list) = list {
            e.close_object(list)?;
        }
        Ok(list)
    }),
    method("get onLine", 0, |_, _| Ok(Value::Bool(true))),
    method("get cookieEnabled", 0, |_, _| Ok(Value::Bool(true))),
    method("get doNotTrack", 0, |e, _| Ok(string(e, "1"))),
    method("get globalPrivacyControl", 0, |_, _| Ok(Value::Bool(true))),
    method("get hardwareConcurrency", 0, |_, _| Ok(Value::Number(4.0))),
    method("get maxTouchPoints", 0, |_, _| Ok(Value::Number(5.0))),
    method("get webdriver", 0, |_, _| Ok(Value::Bool(false))),
    method("get pdfViewerEnabled", 0, |_, _| Ok(Value::Bool(false))),
    method("javaEnabled", 0, |_, _| Ok(Value::Bool(false))),
    method("sendBeacon", 1, |e, c| {
        let target = text_argument(e, c, 0)?;
        let base = page(e).address.clone();
        let whole = join(&base, &target).map(|whole| Parts::of(&whole).origin());
        match whole.filter(|origin| origin != "null") {
            Some(_) => Ok(Value::Bool(true)),
            None => Err(e.wrong("Invalid URL")),
        }
    }),
    method("vibrate", 1, |_, _| Ok(Value::Bool(false))),
];

pub static SCREEN: &[Native] = &[
    method("get width", 0, |e, _| Ok(number(page(e).view().0))),
    method("get height", 0, |e, _| Ok(number(page(e).view().1))),
    method("get availWidth", 0, |e, _| Ok(number(page(e).view().0))),
    method("get availHeight", 0, |e, _| Ok(number(page(e).view().1))),
    method("get colorDepth", 0, |_, _| Ok(Value::Number(24.0))),
    method("get pixelDepth", 0, |_, _| Ok(Value::Number(24.0))),
];

pub static PERFORMANCE: &[Native] = &[
    method("now", 0, |e, _| {
        let now = (e.clock)(e) - world(e).started;
        Ok(Value::Number(now))
    }),
    method("get timeOrigin", 0, |e, _| {
        Ok(Value::Number(world(e).started))
    }),
    method("mark", 1, nothing),
    method("measure", 1, nothing),
    method("clearMarks", 0, nothing),
    method("clearMeasures", 0, nothing),
    method("getEntries", 0, |e, _| Ok(e.array(Vec::new()))),
    method("getEntriesByType", 1, |e, _| Ok(e.array(Vec::new()))),
    method("getEntriesByName", 1, |e, _| Ok(e.array(Vec::new()))),
];

pub static MEDIA: &[Native] = &[
    method("get matches", 0, |e, c| {
        let list = this_held(e, c, Sort::MediaQueryList)?;
        does_match(e, list).map(Value::Bool)
    }),
    method("get media", 0, |e, c| {
        let list = this_held(e, c, Sort::MediaQueryList)?;
        Ok(inside(e, list, 0))
    }),
    method("addListener", 1, |e, c| {
        let list = this_held(e, c, Sort::MediaQueryList)?;
        let work = e.argument(c, 0);
        if work.object().is_some() {
            events::listen(e, list, "change", work, 0, Value::Undefined);
        }
        Ok(Value::Undefined)
    }),
    method("removeListener", 1, |e, c| {
        let name = string(e, "change");
        let work = e.argument(c, 0);
        e.invoke(c.this, "removeEventListener", &[name, work])
    }),
];

fn does_match(engine: &mut Engine, list: ObjectRef) -> Done<bool> {
    let media = inside(engine, list, 0);
    let media = text_of(engine, media)?;
    Ok(conditions::media(
        Cursor::new(&media),
        page(engine).around(),
    ))
}

pub fn media_changed(engine: &mut Engine) -> Done<()> {
    for list in world(engine).media.clone() {
        let does = does_match(engine, list)?;
        if inside(engine, list, 1) != Value::Bool(does) {
            super::set_inside(engine, list, 1, Value::Bool(does));
            events::fire(engine, list, "change", false)?;
        }
    }
    Ok(())
}

fn shelf(engine: &Engine, object: ObjectRef) -> usize {
    usize::from(inside(engine, object, 0) == Value::Number(1.0))
}

pub fn stored(engine: &mut Engine, object: ObjectRef, name: &str) -> Option<String> {
    let shelf = shelf(engine, object);
    world(engine).storage[shelf].get(name).cloned()
}

pub fn store(engine: &mut Engine, object: ObjectRef, name: &str, value: Option<&str>) -> Done<()> {
    let shelf = shelf(engine, object);
    let world = world(engine);
    let held = &mut world.storage[shelf];
    let Some(value) = value else {
        world.has_stored[shelf] |= held.remove(name).is_some();
        return Ok(());
    };
    if held.get(name).is_some_and(|known| known == value) {
        return Ok(());
    }
    let used: usize = held
        .iter()
        .filter(|(known, _)| *known != name)
        .map(|(name, value)| name.len() + value.len())
        .sum();
    if used + name.len() + value.len() > MOST_STORED {
        return Err(fail(engine, "QuotaExceededError", "The storage is full"));
    }
    held.insert(name.into(), value.into());
    world.has_stored[shelf] = true;
    engine.heap.count(name.len() + value.len());
    Ok(())
}

pub fn stored_names(engine: &mut Engine, object: ObjectRef) -> Vec<String> {
    let shelf = shelf(engine, object);
    world(engine).storage[shelf].keys().cloned().collect()
}

pub static STORAGE: &[Native] = &[
    method("get length", 0, |e, c| {
        let object = this_held(e, c, Sort::Storage)?;
        Ok(super::count(stored_names(e, object).len()))
    }),
    method("key", 1, |e, c| {
        let object = this_held(e, c, Sort::Storage)?;
        let place = numbers::to_usize(number_argument(e, c, 0)?);
        let name = stored_names(e, object).get(place).cloned();
        Ok(maybe_string(e, name.as_deref()))
    }),
    method("getItem", 1, |e, c| {
        let object = this_held(e, c, Sort::Storage)?;
        let name = text_argument(e, c, 0)?;
        let value = stored(e, object, &name);
        Ok(maybe_string(e, value.as_deref()))
    }),
    method("setItem", 2, |e, c| {
        let object = this_held(e, c, Sort::Storage)?;
        let (name, value) = (text_argument(e, c, 0)?, text_argument(e, c, 1)?);
        store(e, object, &name, Some(&value))?;
        Ok(Value::Undefined)
    }),
    method("removeItem", 1, |e, c| {
        let object = this_held(e, c, Sort::Storage)?;
        let name = text_argument(e, c, 0)?;
        store(e, object, &name, None)?;
        Ok(Value::Undefined)
    }),
    method("clear", 0, |e, c| {
        let object = this_held(e, c, Sort::Storage)?;
        let shelf = shelf(e, object);
        world(e).storage[shelf].clear();
        world(e).has_stored[shelf] = true;
        Ok(Value::Undefined)
    }),
];

pub fn unpacked(mut data: &[u8]) -> BTreeMap<String, String> {
    let mut words = Vec::new();
    while let Some((length, rest)) = data.split_first_chunk() {
        let length = usize::try_from(u32::from_le_bytes(*length)).unwrap_or(0);
        let Some((word, rest)) = rest.split_at_checked(length) else {
            break;
        };
        words.push(String::from_utf8_lossy(word).into_owned());
        data = rest;
    }
    let pairs = words.as_chunks::<2>().0.iter();
    pairs
        .map(|[name, value]| (name.clone(), value.clone()))
        .collect()
}

pub fn keep_stored(engine: &mut Engine) {
    let world = world(engine);
    for shelf in 0..world.storage.len() {
        if core::mem::take(&mut world.has_stored[shelf]) {
            let mut data = Vec::new();
            for word in world.storage[shelf].iter().flat_map(<[&String; 2]>::from) {
                data.extend(u32::try_from(word.len()).unwrap_or(0).to_le_bytes());
                data.extend(word.as_bytes());
            }
            world.actions.push(Action::Keep(shelf, data));
        }
    }
}

pub fn set_cookie(engine: &mut Engine, text: &str) {
    world(engine).actions.push(Action::Cookie(text.into()));
    let first = text.split(';').next().unwrap_or_default().trim();
    let (name, _) = first.split_once('=').unwrap_or(("", first));
    let is_gone = text.split(';').skip(1).any(|part| {
        let part = part.trim().to_ascii_lowercase();
        part.strip_prefix("max-age=")
            .is_some_and(|age| age.trim().parse::<i64>().is_ok_and(|age| age <= 0))
            || part.contains("1970")
    });
    let cookies = &mut world(engine).cookies;
    let start = format!("{name}=");
    cookies.retain(|known| !known.starts_with(&start));
    if !is_gone && cookies.len() < 100 && first.len() < 4096 {
        cookies.push(first.into());
    }
}

pub fn fonts(engine: &mut Engine) -> Value {
    let made = engine.new_object();
    engine.add_methods(made, FONTS);
    Value::Object(made)
}

fn has_faces(engine: &mut Engine) -> bool {
    let World { page, loader, .. } = world(engine);
    if !loader.has_drawn() {
        return false;
    }
    page.drawn();
    !page.is_waiting_for_faces()
}

pub fn tell_faces(engine: &mut Engine) -> Done<()> {
    if world(engine).face_waits.is_empty() || !has_faces(engine) {
        return Ok(());
    }
    for (promise, value) in core::mem::take(&mut world(engine).face_waits) {
        engine.resolve(promise, value)?;
    }
    Ok(())
}

fn when_lettered(engine: &mut Engine, value: Value) -> Done<Value> {
    let promise = engine.new_promise();
    if has_faces(engine) {
        engine.resolve(promise, value)?;
    } else {
        world(engine).face_waits.push((promise, value));
    }
    Ok(Value::Object(promise))
}

static FONTS: &[Native] = &[
    method("get ready", 0, |e, c| when_lettered(e, c.this)),
    method("get status", 0, |e, _| {
        let status = if has_faces(e) { "loaded" } else { "loading" };
        Ok(string(e, status))
    }),
    method("check", 1, |e, _| Ok(Value::Bool(has_faces(e)))),
    method("load", 1, |e, _| {
        let none = e.array(Vec::new());
        when_lettered(e, none)
    }),
    method("addEventListener", 2, nothing),
    method("removeEventListener", 2, nothing),
];

#[expect(clippy::unnecessary_wraps)]
fn log(engine: &mut Engine, call: &Call) -> Done<Value> {
    const MOST: usize = 200;
    let mut words = Vec::new();
    for value in engine.arguments(call, 0) {
        words.push(match value {
            Value::Object(_) => engine.explain(Thrown::Value(value)),
            value => engine.describe(value),
        });
    }
    let logs = &mut world(engine).logs;
    if logs.len() < MOST {
        logs.push(words.join(" "));
    }
    Ok(Value::Undefined)
}

static CONSOLE: &[Native] = &[
    method("log", 0, log),
    method("info", 0, log),
    method("warn", 0, log),
    method("error", 0, log),
    method("debug", 0, log),
    method("trace", 0, log),
    method("dir", 0, log),
    method("table", 0, log),
    method("group", 0, log),
    method("groupCollapsed", 0, log),
    method("groupEnd", 0, nothing),
    method("assert", 0, nothing),
    method("clear", 0, nothing),
    method("count", 0, nothing),
    method("countReset", 0, nothing),
    method("time", 0, nothing),
    method("timeEnd", 0, nothing),
    method("timeLog", 0, nothing),
];

static CSS: &[Native] = &[
    method("supports", 1, |e, c| {
        let name = text_argument(e, c, 0)?;
        let does = if c.count > 1 {
            let value = text_argument(e, c, 1)?;
            shorthands::is_known(&name)
                && (name.starts_with("--")
                    || conditions::supports_declaration(&name, Cursor::new(&value)))
        } else {
            conditions::supports(Cursor::new(&name))
                || conditions::supports(Cursor::new(&format!("({name})")))
        };
        Ok(Value::Bool(does))
    }),
    method("escape", 1, |e, c| {
        let text = text_argument(e, c, 0)?;
        let mut out = String::new();
        for (place, letter) in text.chars().enumerate() {
            let is_early = place == 0 || place == 1 && text.starts_with('-');
            if letter == '\0' {
                out.push('\u{FFFD}');
            } else if letter.is_control() || letter.is_ascii_digit() && is_early {
                let _ = write!(out, "\\{:x} ", u32::from(letter));
            } else if letter.is_ascii_alphanumeric()
                || !letter.is_ascii()
                || letter == '_'
                || letter == '-' && text.len() > 1
            {
                out.push(letter);
            } else {
                out.push('\\');
                out.push(letter);
            }
        }
        Ok(string(e, &out))
    }),
];

static MAKERS: &[(&str, Native)] = &[
    (
        "Image",
        choscormobile_script::class("Image", 0, |e, c| {
            let id = elements::make(e, "img", Space::Html);
            for (place, name) in ["width", "height"].into_iter().enumerate() {
                if c.count > place {
                    let text = text_argument(e, c, place)?;
                    elements::set(e, id, name, Some(&text))?;
                }
            }
            Ok(wrap(e, id))
        }),
    ),
    (
        "Audio",
        choscormobile_script::class("Audio", 0, |e, c| {
            let id = elements::make(e, "audio", Space::Html);
            if c.count > 0 {
                let text = text_argument(e, c, 0)?;
                elements::set(e, id, "src", Some(&text))?;
            }
            Ok(wrap(e, id))
        }),
    ),
    (
        "Option",
        choscormobile_script::class("Option", 0, |e, c| {
            let id = elements::make(e, "option", Space::Html);
            if c.count > 0 {
                let text = text_argument(e, c, 0)?;
                let text = super::create(e, Content::Text(text));
                document(e).append(id, text);
            }
            if c.count > 1 {
                let value = text_argument(e, c, 1)?;
                elements::set(e, id, "value", Some(&value))?;
            }
            if super::bool_argument(e, c, 2) {
                elements::set(e, id, "selected", Some(""))?;
            }
            if super::bool_argument(e, c, 3) {
                page(e).check(id, true);
            }
            Ok(wrap(e, id))
        }),
    ),
];

static REPLACE: Native = method("", 1, |e, c| {
    let name = e.data(c, 0);
    let name = text_of(e, name)?;
    let value = e.argument(c, 0);
    let global = e.global;
    e.add_value(global, &name, value, Flags::ALL);
    Ok(Value::Undefined)
});

const REPLACEABLE: &str = "self parent length frames opener innerWidth innerHeight outerWidth outerHeight screenX screenY screenLeft screenTop devicePixelRatio scrollX scrollY pageXOffset pageYOffset event";

fn let_replace(engine: &mut Engine) {
    for name in REPLACEABLE.split(' ') {
        let found = WINDOW
            .iter()
            .find(|native| native.name.strip_prefix("get ") == Some(name));
        if let Some(native) = found {
            let get = Value::Object(engine.native(native, &[]));
            let data = [string(engine, name)];
            let set = Value::Object(engine.native(&REPLACE, &data));
            let pair = engine.accessor(get, set);
            let flags = Flags::OPEN.and(Flags::LISTED).and(Flags::ACCESSOR);
            engine.add_value(engine.global, name, pair, flags);
        }
    }
}

pub fn prepare(engine: &mut Engine) {
    let global = engine.global;
    let_replace(engine);
    for (name, methods) in [("console", CONSOLE), ("CSS", CSS)] {
        let made = engine.new_object();
        engine.add_methods(made, methods);
        engine.add_global(name, Value::Object(made));
    }
    let place = held(engine, Sort::Location, Vec::new());
    let pair = [
        engine.native(&GET_LOCATION, &[Value::Object(place)]),
        engine.native(&SET_LOCATION, &[]),
    ]
    .map(Value::Object);
    let pair = engine.accessor(pair[0], pair[1]);
    engine.add_value(global, "location", pair, Flags::LISTED.and(Flags::ACCESSOR));
    for (name, sort, number) in [
        ("history", Sort::History, None),
        ("navigator", Sort::Navigator, None),
        ("screen", Sort::Screen, None),
        ("performance", Sort::Performance, None),
        ("crypto", Sort::Crypto, None),
        ("localStorage", Sort::Storage, Some(0.0)),
        ("sessionStorage", Sort::Storage, Some(1.0)),
    ] {
        let made = match number {
            Some(number) => named(engine, sort, Vec::from([Value::Number(number)])),
            None => held(engine, sort, Vec::new()),
        };
        engine.add_global(name, Value::Object(made));
    }
    for (name, native) in MAKERS {
        let sort = match *name {
            "Image" => Sort::HTMLImageElement,
            "Audio" => Sort::HTMLAudioElement,
            _ => Sort::HTMLOptionElement,
        };
        let prototype = Value::Object(world(engine).prototype(sort));
        let made = engine.native(native, &[]);
        engine.add_value(made, "prototype", prototype, Flags::NONE);
        engine.add_global(name, Value::Object(made));
    }
}

static GET_LOCATION: Native = method("get location", 0, |e, c| Ok(e.data(c, 0)));

static SET_LOCATION: Native = method("set location", 1, |e, c| {
    let target = text_argument(e, c, 0)?;
    go(e, &target)?;
    Ok(Value::Undefined)
});
