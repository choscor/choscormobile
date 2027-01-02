use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::object::Kind;
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method};

use super::classes::Sort;
use super::fields::{
    self, BUBBLES, CANCELABLE, COMPOSED, CORE, CURRENT, PATH, PHASE, PREVENTED, STATE,
    TARGET as AIM, TIME, TRUSTED, TYPE,
};
use super::{
    Key, bool_argument, document, fail, held, inside, option, set_inside, set_slot, slot, sort_of,
    string, text_argument, world, wrap, wrapped,
};
use crate::dom::{Content, Document, NodeId};

const CAPTURES: u32 = 1;
const ONCE: u32 = 2;
const PASSIVE: u32 = 4;
const HANDLER: u32 = 8;
const WIDTH: usize = 4;
const DISPATCH_STEPS: u64 = 100;

const STOPPED: u32 = 1;
const STOPPED_NOW: u32 = 2;
const RUNNING: u32 = 4;
const QUIET: u32 = 8;
const RAW: u32 = 16;

pub static TARGET: &[Native] = &[
    method("addEventListener", 2, |engine, call| {
        let target = target_of(engine, call)?;
        let name = text_argument(engine, call, 0)?;
        let work = engine.argument(call, 1);
        let options = engine.argument(call, 2);
        let mut flags = if captures(engine, options)? {
            CAPTURES
        } else {
            0
        };
        let once = option(engine, options, "once")?;
        let passive = option(engine, options, "passive")?;
        let signal = option(engine, options, "signal")?;
        for (value, flag) in [(once, ONCE), (passive, PASSIVE)] {
            if engine.is_true(value) {
                flags |= flag;
            }
        }
        if passive == Value::Undefined && is_passive(engine, target, &name) {
            flags |= PASSIVE;
        }
        if signal != Value::Undefined
            && signal
                .object()
                .is_none_or(|signal| sort_of(engine, signal) != Some(Sort::AbortSignal))
        {
            return Err(engine.wrong("signal is not an AbortSignal"));
        }
        if work.is_nothing() {
            return Ok(Value::Undefined);
        }
        if work.object().is_none() {
            return Err(engine.wrong("The listener is not an object"));
        }
        listen(engine, target, &name, work, flags, signal);
        Ok(Value::Undefined)
    }),
    method("removeEventListener", 2, |engine, call| {
        let target = target_of(engine, call)?;
        let name = text_argument(engine, call, 0)?;
        let work = engine.argument(call, 1);
        let options = engine.argument(call, 2);
        let flags = if captures(engine, options)? {
            CAPTURES
        } else {
            0
        };
        forget(engine, target, &name, |known, other| {
            known == work && other & (CAPTURES | HANDLER) == flags
        });
        Ok(Value::Undefined)
    }),
    method("dispatchEvent", 1, |engine, call| {
        let target = target_of(engine, call)?;
        let event = engine.argument(call, 0);
        let Some(event) = event
            .object()
            .filter(|event| sort_of(engine, *event).is_some_and(|sort| sort.is_a(Sort::Event)))
        else {
            return Err(engine.wrong("The argument is not an Event"));
        };
        if state(engine, event) & (RUNNING | RAW) != 0 {
            return Err(fail(
                engine,
                "InvalidStateError",
                "The event is already being dispatched",
            ));
        }
        set_inside(engine, event, TRUSTED, Value::Bool(false));
        let is_click = wrapped(engine, call.this).is_some()
            && sort_of(engine, event).is_some_and(|sort| sort.is_a(Sort::MouseEvent))
            && is_named(engine, event, "click");
        if is_click {
            return super::forms::click(engine, call.this, event).map(Value::Bool);
        }
        dispatch(engine, target, event).map(Value::Bool)
    }),
];

fn is_passive(engine: &mut Engine, target: ObjectRef, name: &str) -> bool {
    if !matches!(name, "touchstart" | "touchmove" | "wheel" | "mousewheel") {
        return false;
    }
    if target == engine.global {
        return true;
    }
    let Some(id) = wrapped(engine, Value::Object(target)) else {
        return false;
    };
    let element = world(engine).page.document.element(id);
    id == Document::ROOT || element.is_some_and(|element| element.is("html") || element.is("body"))
}

pub static EVENT: &[Native] = &[
    method("get type", 0, |e, c| read(e, c, TYPE)),
    method("get target", 0, |e, c| read(e, c, AIM)),
    method("get srcElement", 0, |e, c| read(e, c, AIM)),
    method("get currentTarget", 0, |e, c| read(e, c, CURRENT)),
    method("get eventPhase", 0, |e, c| read(e, c, PHASE)),
    method("get bubbles", 0, |e, c| read(e, c, BUBBLES)),
    method("get cancelable", 0, |e, c| read(e, c, CANCELABLE)),
    method("get composed", 0, |e, c| read(e, c, COMPOSED)),
    method("get defaultPrevented", 0, |e, c| read(e, c, PREVENTED)),
    method("get timeStamp", 0, |e, c| read(e, c, TIME)),
    method("get isTrusted", 0, |e, c| read(e, c, TRUSTED)),
    method("get returnValue", 0, |e, c| {
        let is_prevented = read(e, c, PREVENTED)?;
        Ok(Value::Bool(is_prevented != Value::Bool(true)))
    }),
    method("set returnValue", 1, |e, c| {
        if !bool_argument(e, c, 0) {
            let event = this_event(e, c)?;
            prevent(e, event);
        }
        Ok(Value::Undefined)
    }),
    method("get cancelBubble", 0, |e, c| {
        let event = this_event(e, c)?;
        Ok(Value::Bool(state(e, event) & STOPPED != 0))
    }),
    method("set cancelBubble", 1, |e, c| {
        if bool_argument(e, c, 0) {
            add_state(e, c, STOPPED)?;
        }
        Ok(Value::Undefined)
    }),
    method("stopPropagation", 0, |e, c| add_state(e, c, STOPPED)),
    method("stopImmediatePropagation", 0, |e, c| {
        add_state(e, c, STOPPED | STOPPED_NOW)
    }),
    method("preventDefault", 0, |e, c| {
        let event = this_event(e, c)?;
        prevent(e, event);
        Ok(Value::Undefined)
    }),
    method("composedPath", 0, |e, c| {
        let event = this_event(e, c)?;
        if inside(e, event, CURRENT) == Value::Null {
            return Ok(e.array(Vec::new()));
        }
        let path = inside(e, event, PATH);
        let path = e.list_from(path)?;
        let hearer = wrapped(e, inside(e, event, CURRENT));
        let path = path
            .into_iter()
            .filter(|one| wrapped(e, *one).is_none_or(|id| is_open_to(document(e), id, hearer)));
        let path = path.collect();
        Ok(e.array(path))
    }),
    method("initEvent", 1, |e, c| {
        let event = this_event(e, c)?;
        init(e, c, event)?;
        Ok(Value::Undefined)
    }),
];

pub static CUSTOM: &[Native] = &[method("initCustomEvent", 1, |e, c| {
    let event = this_event(e, c)?;
    if init(e, c, event)? {
        let detail = e.argument(c, 3);
        set_inside(e, event, CORE, detail);
    }
    Ok(Value::Undefined)
})];

pub static POINTER: &[Native] = &[
    method("getCoalescedEvents", 0, |e, c| {
        let is_own = plain_field(e, c, "isTrusted")? == Value::Bool(true);
        Ok(e.array(if is_own {
            Vec::from([c.this])
        } else {
            Vec::new()
        }))
    }),
    method("getPredictedEvents", 0, |e, _| Ok(e.array(Vec::new()))),
];

pub static MOUSE: &[Native] = &[
    method("get pageX", 0, |e, c| mouse_place(e, c, "clientX")),
    method("get pageY", 0, |e, c| mouse_place(e, c, "clientY")),
    method("get x", 0, |e, c| plain_field(e, c, "clientX")),
    method("get y", 0, |e, c| plain_field(e, c, "clientY")),
    method("get offsetX", 0, |e, c| {
        super::places::offset_in(e, c, true)
    }),
    method("get offsetY", 0, |e, c| {
        super::places::offset_in(e, c, false)
    }),
    method("get which", 0, |e, c| {
        let button = plain_field(e, c, "button")?;
        let button = e.to_number(button)?;
        Ok(Value::Number(button + 1.0))
    }),
];

pub static KEYS: &[Native] = &[method("getModifierState", 1, |e, c| {
    let name = match text_argument(e, c, 0)?.as_str() {
        "Control" => "ctrlKey",
        "Shift" => "shiftKey",
        "Alt" => "altKey",
        "Meta" => "metaKey",
        _ => return Ok(Value::Bool(false)),
    };
    plain_field(e, c, name)
})];

pub static CONTROLLER: &[Native] = &[
    method("get signal", 0, |e, c| {
        let controller = super::this_held(e, c, Sort::AbortController)?;
        Ok(inside(e, controller, 0))
    }),
    method("abort", 0, |e, c| {
        let controller = super::this_held(e, c, Sort::AbortController)?;
        let reason = e.argument(c, 0);
        if let Value::Object(signal) = inside(e, controller, 0) {
            abort(e, signal, reason)?;
        }
        Ok(Value::Undefined)
    }),
];

pub static SIGNALS: &[Native] = &[
    method("abort", 0, |e, c| {
        let reason = e.argument(c, 0);
        let signal = new_signal(e);
        abort(e, signal, reason)?;
        Ok(Value::Object(signal))
    }),
    method("timeout", 1, |e, c| {
        let wait = super::number_argument(e, c, 0)?;
        let signal = new_signal(e);
        let work = Value::Object(e.native(&TIMED_OUT, &[Value::Object(signal)]));
        super::timers::add(e, work, Vec::new(), wait, false);
        Ok(Value::Object(signal))
    }),
    method("any", 1, |e, c| {
        let signals = e.argument(c, 0);
        let signals = e.list_from(signals)?;
        let made = new_signal(e);
        for signal in signals {
            let Value::Object(signal) = signal else {
                return Err(e.wrong("This is not an AbortSignal"));
            };
            if inside(e, signal, 0) == Value::Bool(true) {
                let reason = inside(e, signal, 1);
                abort(e, made, reason)?;
                break;
            }
            let work = Value::Object(e.native(&PASS_ON, &[Value::Object(made)]));
            listen(e, signal, "abort", work, ONCE, Value::Undefined);
        }
        Ok(Value::Object(made))
    }),
];

static TIMED_OUT: Native = method("", 0, |e, c| {
    if let Value::Object(signal) = e.data(c, 0) {
        let Thrown::Value(reason) = fail(e, "TimeoutError", "The time is over") else {
            return Ok(Value::Undefined);
        };
        abort(e, signal, reason)?;
    }
    Ok(Value::Undefined)
});

static PASS_ON: Native = method("", 1, |e, c| {
    if let (Value::Object(signal), Value::Object(from)) = (e.data(c, 0), c.this) {
        let reason = inside(e, from, 1);
        abort(e, signal, reason)?;
    }
    Ok(Value::Undefined)
});

pub static SIGNAL: &[Native] = &[
    method("get aborted", 0, |e, c| {
        let signal = super::this_held(e, c, Sort::AbortSignal)?;
        Ok(inside(e, signal, 0))
    }),
    method("get reason", 0, |e, c| {
        let signal = super::this_held(e, c, Sort::AbortSignal)?;
        Ok(inside(e, signal, 1))
    }),
    method("throwIfAborted", 0, |e, c| {
        let signal = super::this_held(e, c, Sort::AbortSignal)?;
        if inside(e, signal, 0) == Value::Bool(true) {
            return Err(Thrown::Value(inside(e, signal, 1)));
        }
        Ok(Value::Undefined)
    }),
    method("get onabort", 0, |e, c| handler(e, c.this, "abort")),
    method("set onabort", 1, |e, c| {
        let work = e.argument(c, 0);
        set_handler(e, c.this, "abort", work);
        Ok(Value::Undefined)
    }),
];

static READ_HANDLER: Native = method("", 0, |e, c| {
    let name = e.data(c, 0);
    let name = super::text_of(e, name)?;
    let this = this_or_window(e, c);
    handler(e, this, &name)
});

static WRITE_HANDLER: Native = method("", 1, |e, c| {
    let name = e.data(c, 0);
    let name = super::text_of(e, name)?;
    let this = this_or_window(e, c);
    let work = e.argument(c, 0);
    set_handler(e, this, &name, work);
    Ok(Value::Undefined)
});

const HANDLERS: &str = "abort animationcancel animationend animationiteration animationstart auxclick beforeinput beforetoggle blur cancel canplay canplaythrough change click close contextmenu copy cuechange cut dblclick drag dragend dragenter dragleave dragover dragstart drop durationchange emptied ended error focus formdata gotpointercapture input invalid keydown keypress keyup load loadeddata loadedmetadata loadstart lostpointercapture mousedown mouseenter mouseleave mousemove mouseout mouseover mouseup paste pause play playing pointercancel pointerdown pointerenter pointerleave pointermove pointerout pointerover pointerup progress ratechange reset resize scroll scrollend securitypolicyviolation seeked seeking select selectionchange selectstart slotchange stalled submit suspend timeupdate toggle touchcancel touchend touchmove touchstart transitioncancel transitionend transitionrun transitionstart volumechange waiting wheel";
const WINDOW_HANDLERS: &str = "afterprint beforeprint beforeunload hashchange languagechange message messageerror offline online pagehide pageshow popstate rejectionhandled storage unhandledrejection unload";

pub fn add_handlers(engine: &mut Engine, object: ObjectRef, is_window: bool) {
    let more = if is_window { WINDOW_HANDLERS } else { "" };
    for name in HANDLERS.split(' ').chain(more.split(' ')) {
        if !name.is_empty() {
            add_handler(engine, object, name);
        }
    }
}

pub fn add_handler(engine: &mut Engine, object: ObjectRef, name: &str) {
    use choscormobile_script::shape::Flags;
    let data = [string(engine, name)];
    let get = Value::Object(engine.native(&READ_HANDLER, &data));
    let set = Value::Object(engine.native(&WRITE_HANDLER, &data));
    let pair = engine.accessor(get, set);
    let flags = Flags::OPEN.and(Flags::LISTED).and(Flags::ACCESSOR);
    engine.add_value(object, &format!("on{name}"), pair, flags);
}

const fn this_or_window(engine: &Engine, call: &Call) -> Value {
    if call.this.is_nothing() {
        Value::Object(engine.global)
    } else {
        call.this
    }
}

fn target_of(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    match this_or_window(engine, call) {
        Value::Object(object) => Ok(object),
        _ => Err(engine.wrong("Illegal invocation")),
    }
}

fn captures(engine: &mut Engine, options: Value) -> Done<bool> {
    let value = match options {
        Value::Object(_) => option(engine, options, "capture")?,
        _ => options,
    };
    Ok(engine.is_true(value))
}

fn flags_of(value: Value) -> u32 {
    match value {
        Value::Number(number) => choscormobile_script::numbers::to_u32(number),
        _ => 0,
    }
}

fn listeners(engine: &mut Engine, target: ObjectRef) -> Option<ObjectRef> {
    slot(engine, target, Key::Listeners)?.object()
}

pub fn listen(
    engine: &mut Engine,
    target: ObjectRef,
    name: &str,
    work: Value,
    flags: u32,
    signal: Value,
) {
    let hears_touch = ["touch", "pointer", "mouse"]
        .iter()
        .any(|start| name.starts_with(start));
    world(engine).hears_touch |= hears_touch;
    let name = Value::Symbol(engine.heap.atoms.intern(name));
    let list = listeners(engine, target).unwrap_or_else(|| {
        let list = engine.heap.plain(None, Kind::Held(0, Vec::new()));
        set_slot(engine, target, Key::Listeners, Value::Object(list));
        list
    });
    let Some(values) = engine.heap.object_mut(list).held_mut() else {
        return;
    };
    let kind = CAPTURES | HANDLER;
    let is_known = values.chunks(WIDTH).any(|entry| {
        entry[0] == name && entry[1] == work && flags_of(entry[2]) & kind == flags & kind
    });
    if !is_known {
        values.extend([name, work, Value::Number(flags.into()), signal]);
        engine.heap.count(WIDTH * size_of::<Value>());
    }
}

fn forget(
    engine: &mut Engine,
    target: ObjectRef,
    name: &str,
    is_it: impl Fn(Value, u32) -> bool,
) -> bool {
    let name = Value::Symbol(engine.heap.atoms.intern(name));
    let Some(list) = listeners(engine, target) else {
        return false;
    };
    let Some(values) = engine.heap.object_mut(list).held_mut() else {
        return false;
    };
    let mut entries = values.chunks(WIDTH);
    let found = entries.position(|entry| entry[0] == name && is_it(entry[1], flags_of(entry[2])));
    if let Some(place) = found {
        values.drain(place * WIDTH..(place + 1) * WIDTH);
    }
    found.is_some()
}

fn entries(engine: &mut Engine, target: ObjectRef, name: Value) -> Vec<(Value, u32, Value)> {
    let Some(list) = listeners(engine, target) else {
        return Vec::new();
    };
    let Some(values) = engine.heap.object(list).held(0) else {
        return Vec::new();
    };
    let entries = values.chunks(WIDTH).filter(|entry| entry[0] == name);
    entries
        .map(|entry| (entry[1], flags_of(entry[2]), entry[3]))
        .collect()
}

pub fn handler(engine: &mut Engine, target: Value, name: &str) -> Done<Value> {
    let Some(target) = for_window(engine, target, name) else {
        return Ok(Value::Null);
    };
    ready_handler(engine, target, name)?;
    let name = Value::Symbol(engine.heap.atoms.intern(name));
    let entries = entries(engine, target, name);
    let found = entries.iter().find(|(_, flags, _)| flags & HANDLER != 0);
    Ok(found.map_or(Value::Null, |(work, ..)| *work))
}

fn for_window(engine: &mut Engine, target: Value, name: &str) -> Option<ObjectRef> {
    let is_shared = ["blur", "error", "focus", "load", "resize", "scroll"].contains(&name)
        || WINDOW_HANDLERS.split(' ').any(|known| known == name);
    if is_shared
        && let Some(id) = wrapped(engine, target)
        && let Some(element) = world(engine).page.document.element(id)
        && (element.is("body") || element.is("frameset"))
    {
        return Some(engine.global);
    }
    target.object()
}

pub fn set_handler(engine: &mut Engine, target: Value, name: &str, work: Value) {
    let Some(target) = for_window(engine, target, name) else {
        return;
    };
    if work.object().is_none() {
        forget(engine, target, name, |_, flags| flags & HANDLER != 0);
        if let Some(id) = wrapped(engine, Value::Object(target)) {
            world(engine).silenced.insert((id, name.into()));
        }
        return;
    }
    let atom = Value::Symbol(engine.heap.atoms.intern(name));
    if let Some(list) = listeners(engine, target)
        && let Some(values) = engine.heap.object_mut(list).held_mut()
    {
        let mut entries = values.chunks_mut(WIDTH);
        let known = entries.find(|entry| entry[0] == atom && flags_of(entry[2]) & HANDLER != 0);
        if let Some(entry) = known {
            entry[1] = work;
            return;
        }
    }
    listen(engine, target, name, work, HANDLER, Value::Undefined);
}

pub fn attribute_changed(engine: &mut Engine, id: NodeId, name: &str) {
    let Some(name) = name.strip_prefix("on") else {
        return;
    };
    world(engine).silenced.remove(&(id, String::from(name)));
    let target = wrap(engine, id);
    if let Some(target) = for_window(engine, target, name) {
        forget(engine, target, name, |_, flags| flags & HANDLER != 0);
    }
}

fn is_inert(engine: &mut Engine, id: NodeId) -> bool {
    let document = document(engine);
    let root = document.top_of(id);
    if root == Document::ROOT || root == id {
        return false;
    }
    match document.node(root).content {
        Content::Document => true,
        Content::Fragment => document.is_contents(root),
        _ => false,
    }
}

fn ready_handler(engine: &mut Engine, target: ObjectRef, name: &str) -> Done<()> {
    let id = if target == engine.global {
        super::documents::body(engine)
    } else {
        wrapped(engine, Value::Object(target))
    };
    let Some(id) = id.filter(|id| !is_inert(engine, *id)) else {
        return Ok(());
    };
    let world = world(engine);
    let Some(element) = world.page.document.element(id) else {
        return Ok(());
    };
    let is_body = element.is("body");
    if is_body
        && target != engine.global
        && for_window(engine, Value::Object(target), name) != Some(target)
    {
        return Ok(());
    }
    let world = super::world(engine);
    let source = world
        .page
        .document
        .element(id)
        .and_then(|element| element.attribute(&format!("on{name}")));
    let Some(source) = source.map(String::from) else {
        return Ok(());
    };
    if world.silenced.contains(&(id, name.into())) {
        return Ok(());
    }
    let atom = Value::Symbol(engine.heap.atoms.intern(name));
    let known = entries(engine, target, atom);
    if known.iter().any(|(_, flags, _)| flags & HANDLER != 0) {
        return Ok(());
    }
    let parameters = if target == engine.global && name == "error" {
        "event, source, lineno, colno, error"
    } else {
        "event"
    };
    match engine.new_function("function", "anonymous", parameters, &source) {
        Ok(work) => listen(engine, target, name, work, HANDLER, Value::Undefined),
        Err(thrown) => {
            super::world(engine).silenced.insert((id, name.into()));
            super::report(engine, thrown)?;
        }
    }
    Ok(())
}

fn this_event(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    if let Value::Object(object) = call.this
        && sort_of(engine, object).is_some_and(|sort| sort.is_a(Sort::Event))
    {
        return Ok(object);
    }
    Err(engine.wrong("Illegal invocation"))
}

fn read(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let event = this_event(engine, call)?;
    Ok(inside(engine, event, place))
}

fn plain_field(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let event = this_event(engine, call)?;
    Ok(field(engine, event, name))
}

pub fn field(engine: &Engine, event: ObjectRef, name: &str) -> Value {
    let place = sort_of(engine, event).and_then(|sort| fields::place_of(sort, name));
    place.map_or(Value::Undefined, |place| inside(engine, event, place))
}

fn mouse_place(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let at = plain_field(engine, call, name)?;
    let at = engine.to_number(at)?;
    let scroll = world(engine).scroll;
    let by = if name == "clientX" {
        scroll.0
    } else {
        scroll.1
    };
    Ok(Value::Number(at + f64::from(by)))
}

fn state(engine: &Engine, event: ObjectRef) -> u32 {
    flags_of(inside(engine, event, STATE))
}

fn set_state(engine: &mut Engine, event: ObjectRef, flag: u32, is_on: bool) {
    let state = state(engine, event);
    let state = if is_on { state | flag } else { state & !flag };
    set_inside(engine, event, STATE, Value::Number(state.into()));
}

fn add_state(engine: &mut Engine, call: &Call, flag: u32) -> Done<Value> {
    let event = this_event(engine, call)?;
    set_state(engine, event, flag, true);
    Ok(Value::Undefined)
}

pub fn prevent(engine: &mut Engine, event: ObjectRef) {
    if inside(engine, event, CANCELABLE) == Value::Bool(true) && state(engine, event) & QUIET == 0 {
        set_inside(engine, event, PREVENTED, Value::Bool(true));
    }
}

pub fn is_named(engine: &mut Engine, event: ObjectRef, name: &str) -> bool {
    let known = inside(engine, event, TYPE);
    super::text_of(engine, known).is_ok_and(|known| known == name)
}

fn init(engine: &mut Engine, call: &Call, event: ObjectRef) -> Done<bool> {
    let name = text_argument(engine, call, 0)?;
    if state(engine, event) & RUNNING != 0 {
        return Ok(false);
    }
    let name = string(engine, &name);
    let (bubbles, cancelable) = (
        bool_argument(engine, call, 1),
        bool_argument(engine, call, 2),
    );
    for (place, value) in [
        (TYPE, name),
        (AIM, Value::Null),
        (BUBBLES, Value::Bool(bubbles)),
        (CANCELABLE, Value::Bool(cancelable)),
        (PREVENTED, Value::Bool(false)),
        (TRUSTED, Value::Bool(false)),
        (STATE, Value::Number(0.0)),
    ] {
        set_inside(engine, event, place, value);
    }
    Ok(true)
}

fn core(
    engine: &mut Engine,
    name: Value,
    [bubbles, cancelable, composed]: [bool; 3],
) -> Vec<Value> {
    let time = world(engine).now - world(engine).started;
    Vec::from([
        name,
        Value::Null,
        Value::Null,
        Value::Number(0.0),
        Value::Bool(bubbles),
        Value::Bool(cancelable),
        Value::Bool(composed),
        Value::Bool(false),
        Value::Number(time),
        Value::Bool(false),
        Value::Number(0.0),
        Value::Undefined,
    ])
}

pub fn construct(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let name = text_argument(engine, call, 0)?;
    let name = string(engine, &name);
    let options = engine.argument(call, 1);
    if !options.is_nothing() && options.object().is_none() {
        return Err(engine.wrong("The options are not an object"));
    }
    let mut flags = [false; 3];
    for (flag, name) in flags.iter_mut().zip(["bubbles", "cancelable", "composed"]) {
        let value = option(engine, options, name)?;
        *flag = engine.is_true(value);
    }
    let mut values = core(engine, name, flags);
    values.extend(fields::read(engine, sort, options)?);
    Ok(Value::Object(held(engine, sort, values)))
}

pub fn raw(engine: &mut Engine, sort: Sort) -> Done<Value> {
    let name = string(engine, "");
    let mut values = core(engine, name, [false; 3]);
    values.extend(fields::read(engine, sort, Value::Undefined)?);
    values[STATE] = Value::Number(RAW.into());
    Ok(Value::Object(held(engine, sort, values)))
}

pub fn new(
    engine: &mut Engine,
    sort: Sort,
    name: &str,
    (bubbles, cancelable): (bool, bool),
    given: &[(&str, Value)],
) -> ObjectRef {
    let is_composed = sort.is_a(Sort::UIEvent) || name == "input";
    let name = string(engine, name);
    let mut values = core(engine, name, [bubbles, cancelable, is_composed]);
    values[TRUSTED] = Value::Bool(true);
    if let Ok(more) = fields::read(engine, sort, Value::Undefined) {
        values.extend(more);
    }
    for (name, value) in given {
        if let Some(place) = fields::place_of(sort, name) {
            values[place] = *value;
        }
    }
    held(engine, sort, values)
}

pub fn fire(engine: &mut Engine, target: ObjectRef, name: &str, bubbles: bool) -> Done<bool> {
    let event = new(engine, Sort::Event, name, (bubbles, false), &[]);
    dispatch(engine, target, event)
}

pub fn fire_at(engine: &mut Engine, id: NodeId, name: &str, bubbles: bool) -> Done<bool> {
    let Value::Object(target) = wrap(engine, id) else {
        return Ok(true);
    };
    fire(engine, target, name, bubbles)
}

fn is_open_to(document: &Document, id: NodeId, hearer: Option<NodeId>) -> bool {
    let mut at = id;
    loop {
        let root = document.root_of(at);
        let Some(shadow) = document.shadows.get(&root) else {
            return true;
        };
        let is_inside = hearer.is_some_and(|hearer| document.is_deep_within(hearer, root));
        if !shadow.is_open && !is_inside {
            return false;
        }
        at = shadow.host;
    }
}

struct Stop {
    object: ObjectRef,
    target: NodeId,
    related: Option<NodeId>,
}

fn path_of(
    engine: &mut Engine,
    target: ObjectRef,
    name: &str,
    is_composed: bool,
    related: Option<NodeId>,
) -> Vec<Stop> {
    let Some(id) = wrapped(engine, Value::Object(target)) else {
        return Vec::from([Stop {
            object: target,
            target: Document::ROOT,
            related,
        }]);
    };
    let attribute = format!("on{name}");
    let world = world(engine);
    let document = &world.page.document;
    let has_shadows = !document.shadows.is_empty();
    let first_root = document.root_of(id);
    let mut above = Vec::new();
    let mut next = Some(id);
    let mut last = id;
    while let Some(at) = next {
        let (mut aim, mut other) = (id, related);
        if has_shadows {
            aim = document.told(id, at);
            other = related.map(|related| document.told(related, at));
            if at != id && at == aim && other == Some(aim) {
                last = id;
                break;
            }
        }
        last = at;
        let has_attribute = document
            .element(at)
            .is_some_and(|element| element.attribute(&attribute).is_some());
        let is_known = matches!(world.wrappers.get(at.index()), Some(Some(_)));
        if at == id || has_attribute || is_known {
            above.push((at, aim, other));
        }
        next = match document.slot_of(at) {
            Some(slot) => Some(slot),
            None => document.parent(at).or_else(|| {
                let host = document.host_of(at);
                host.filter(|_| is_composed || at != first_root)
            }),
        };
    }
    let mut path = Vec::new();
    for (at, target, related) in above {
        if let Value::Object(object) = wrap(engine, at) {
            path.push(Stop {
                object,
                target,
                related,
            });
        }
    }
    if last == Document::ROOT && name != "load" {
        let object = engine.global;
        let document = super::document(engine);
        path.push(Stop {
            object,
            target: document.told(id, Document::ROOT),
            related: related.map(|related| document.told(related, Document::ROOT)),
        });
    }
    path
}

pub fn dispatch(engine: &mut Engine, target: ObjectRef, event: ObjectRef) -> Done<bool> {
    let name = inside(engine, event, TYPE);
    let name = super::text_of(engine, name)?;
    engine.keep(&[Value::Object(target), Value::Object(event)]);
    let is_composed = inside(engine, event, COMPOSED) == Value::Bool(true);
    let related = wrapped(engine, field(engine, event, "relatedTarget"));
    let path = path_of(engine, target, &name, is_composed, related);
    let values: Vec<Value> = path.iter().map(|stop| Value::Object(stop.object)).collect();
    engine.keep(&values);
    let values = engine.array(values);
    set_inside(engine, event, PATH, values);
    set_inside(engine, event, AIM, Value::Object(target));
    set_state(engine, event, RUNNING, true);
    engine.spend(DISPATCH_STEPS);
    let result = pass(engine, &path, event, &name);
    set_state(engine, event, RUNNING | STOPPED | STOPPED_NOW, false);
    set_inside(engine, event, PHASE, Value::Number(0.0));
    set_inside(engine, event, CURRENT, Value::Null);
    set_inside(engine, event, PATH, Value::Undefined);
    result?;
    if !document(engine).shadows.is_empty()
        && let Some(stop) = path.last()
    {
        aim(engine, event, stop);
        let held = document(engine);
        if held.host_of(held.root_of(stop.target)).is_some() {
            set_inside(engine, event, AIM, Value::Null);
            let sort = sort_of(engine, event);
            let place = sort.and_then(|sort| fields::place_of(sort, "relatedTarget"));
            if let Some(place) = place {
                set_inside(engine, event, place, Value::Null);
            }
        }
    }
    Ok(inside(engine, event, PREVENTED) != Value::Bool(true))
}

fn aim(engine: &mut Engine, event: ObjectRef, stop: &Stop) {
    let known = inside(engine, event, AIM);
    if wrapped(engine, known).is_none() {
        return;
    }
    let target = wrap(engine, stop.target);
    set_inside(engine, event, AIM, target);
    let sort = sort_of(engine, event);
    let place = sort.and_then(|sort| fields::place_of(sort, "relatedTarget"));
    if let (Some(place), Some(related)) = (place, stop.related) {
        let related = wrap(engine, related);
        set_inside(engine, event, place, related);
    }
}

fn pass(engine: &mut Engine, path: &[Stop], event: ObjectRef, name: &str) -> Done<()> {
    let bubbles = inside(engine, event, BUBBLES) == Value::Bool(true);
    let has_shadows = !document(engine).shadows.is_empty();
    let is_aim: Vec<bool> = path
        .iter()
        .enumerate()
        .map(|(place, stop)| {
            place == 0 || wrapped(engine, Value::Object(stop.object)) == Some(stop.target)
        })
        .collect();
    for (stop, is_aim) in path.iter().zip(&is_aim).rev() {
        if has_shadows {
            aim(engine, event, stop);
        }
        call_listeners(engine, stop.object, event, name, (*is_aim, true))?;
    }
    for (stop, is_aim) in path.iter().zip(&is_aim) {
        if *is_aim || bubbles {
            if has_shadows {
                aim(engine, event, stop);
            }
            call_listeners(engine, stop.object, event, name, (*is_aim, false))?;
        }
    }
    Ok(())
}

fn call_listeners(
    engine: &mut Engine,
    object: ObjectRef,
    event: ObjectRef,
    name: &str,
    (is_aim, is_capturing): (bool, bool),
) -> Done<()> {
    if state(engine, event) & STOPPED != 0 {
        return Ok(());
    }
    if !is_capturing {
        ready_handler(engine, object, name)?;
    }
    let atom = Value::Symbol(engine.heap.atoms.intern(name));
    let list = entries(engine, object, atom);
    if list.is_empty() {
        return Ok(());
    }
    let phase = match (is_aim, is_capturing) {
        (true, _) => 2.0,
        (_, true) => 1.0,
        _ => 3.0,
    };
    set_inside(engine, event, PHASE, Value::Number(phase));
    set_inside(engine, event, CURRENT, Value::Object(object));
    let this = Value::Object(object);
    for (work, flags, signal) in list {
        if (flags & CAPTURES != 0) != is_capturing {
            continue;
        }
        let now = entries(engine, object, atom);
        if !now
            .iter()
            .any(|(known, other, _)| *known == work && *other == flags)
        {
            continue;
        }
        let is_aborted = signal
            .object()
            .is_some_and(|signal| inside(engine, signal, 0) == Value::Bool(true));
        if flags & ONCE != 0 || is_aborted {
            forget(engine, object, name, |known, other| {
                known == work && other == flags
            });
        }
        if is_aborted {
            continue;
        }
        set_state(engine, event, QUIET, flags & PASSIVE != 0);
        let before = core::mem::replace(&mut world(engine).event, Value::Object(event));
        let result = call_one(engine, work, this, event, flags, name);
        world(engine).event = before;
        set_state(engine, event, QUIET, false);
        if let Err(thrown) = result {
            super::report(engine, thrown)?;
        }
        if state(engine, event) & STOPPED_NOW != 0 {
            break;
        }
    }
    Ok(())
}

fn call_one(
    engine: &mut Engine,
    work: Value,
    this: Value,
    event: ObjectRef,
    flags: u32,
    name: &str,
) -> Done<()> {
    let argument = Value::Object(event);
    if flags & HANDLER == 0 {
        if engine.is_callable(work) {
            engine.call(work, this, &[argument])?;
        } else {
            let method = engine.heap.atoms.intern("handleEvent");
            let method = engine.get(work, method)?;
            engine.call(method, work, &[argument])?;
        }
        return Ok(());
    }
    if !engine.is_callable(work) {
        return Ok(());
    }
    let is_error = name == "error" && sort_of(engine, event) == Some(Sort::ErrorEvent);
    let result = if is_error && this == Value::Object(engine.global) {
        let values = ["message", "filename", "lineno", "colno", "error"]
            .map(|name| field(engine, event, name));
        let result = engine.call(work, this, &values)?;
        Value::Bool(result != Value::Bool(true))
    } else {
        engine.call(work, this, &[argument])?
    };
    if result == Value::Bool(false) {
        prevent(engine, event);
    }
    Ok(())
}

pub fn report(engine: &mut Engine, value: Value) -> Done<()> {
    engine.keep(&[value]);
    let text = engine.explain(Thrown::Value(value));
    let first = text.lines().next().unwrap_or_default();
    let message = string(engine, &format!("Uncaught {first}"));
    let window = world(engine);
    window.logs.push(text);
    if window.is_reporting {
        return Ok(());
    }
    window.is_reporting = true;
    let place = window.logs.last().and_then(|text| place_in(text));
    let (file, line, column) = place.unwrap_or_else(|| (world_address(engine), 0, 0));
    let file = string(engine, &file);
    let given = [
        ("message", message),
        ("error", value),
        ("filename", file),
        ("lineno", Value::Number(line.into())),
        ("colno", Value::Number(column.into())),
    ];
    let event = new(engine, Sort::ErrorEvent, "error", (false, true), &given);
    let global = engine.global;
    let result = dispatch(engine, global, event);
    world(engine).is_reporting = false;
    result.map(drop)
}

fn place_in(text: &str) -> Option<(String, u32, u32)> {
    let line = text.lines().find(|line| line.starts_with("    at "))?;
    let place = line.rsplit_once(" (").map_or_else(
        || line.trim_start().strip_prefix("at "),
        |(_, place)| place.strip_suffix(')'),
    )?;
    let (rest, column) = place.rsplit_once(':')?;
    let (file, line) = rest.rsplit_once(':')?;
    let file = file.split('#').next().unwrap_or(file);
    Some((file.into(), line.parse().ok()?, column.parse().ok()?))
}

fn world_address(engine: &mut Engine) -> String {
    world(engine).address.clone()
}

pub fn report_rejection(engine: &mut Engine, promise: ObjectRef, reason: Value) -> Done<()> {
    let given = [("promise", Value::Object(promise)), ("reason", reason)];
    let sort = Sort::PromiseRejectionEvent;
    let event = new(engine, sort, "unhandledrejection", (false, true), &given);
    dispatch(engine, engine.global, event)?;
    let text = engine.explain(Thrown::Value(reason));
    world(engine)
        .logs
        .push(format!("Uncaught (in promise) {text}"));
    Ok(())
}

pub fn new_signal(engine: &mut Engine) -> ObjectRef {
    let values = Vec::from([Value::Bool(false), Value::Undefined]);
    held(engine, Sort::AbortSignal, values)
}

pub fn new_controller(engine: &mut Engine) -> Value {
    let signal = Value::Object(new_signal(engine));
    Value::Object(held(engine, Sort::AbortController, Vec::from([signal])))
}

pub fn abort(engine: &mut Engine, signal: ObjectRef, reason: Value) -> Done<()> {
    if inside(engine, signal, 0) == Value::Bool(true) {
        return Ok(());
    }
    let reason = if reason == Value::Undefined {
        match fail(engine, "AbortError", "The operation was aborted") {
            Thrown::Value(value) => value,
            thrown => return Err(thrown),
        }
    } else {
        reason
    };
    set_inside(engine, signal, 0, Value::Bool(true));
    set_inside(engine, signal, 1, reason);
    fire(engine, signal, "abort", false)?;
    Ok(())
}
