use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::object::Kind;
use choscormobile_script::{Call, Done, Engine, Native, method, numbers};

use super::classes::Sort;
use super::copies::{IS_CLOSED, PEER};
use super::parcels::pack;
use super::{
    Action, fail, held, inside, option, page, set_inside, sort_of, string, text_of, this_held,
    this_node, timers, world,
};
use crate::address::{Parts, join};
use crate::dom::NodeId;
use crate::family::{Mail, TOP};

pub fn window_of(engine: &mut Engine, id: u32) -> Value {
    if page(engine).family.id == id {
        return Value::Object(engine.global);
    }
    if let Some(known) = world(engine).relatives.get(&id) {
        return Value::Object(*known);
    }
    let values = Vec::from([Value::Number(id.into())]);
    let made = held(engine, Sort::WindowProxy, values);
    world(engine).relatives.insert(id, made);
    Value::Object(made)
}

pub fn parent(engine: &mut Engine) -> Value {
    let family = &page(engine).family;
    let id = family.parent.unwrap_or(family.id);
    window_of(engine, id)
}

pub fn window_in(engine: &mut Engine, frame: NodeId) -> Value {
    let id = page(engine).family.id_of(frame);
    window_of(engine, id)
}

pub fn at(engine: &mut Engine, place: usize) -> Option<Value> {
    let frame = *page(engine).frames().get(place)?;
    Some(window_in(engine, frame))
}

fn id_of(engine: &mut Engine, call: &Call, sort: Sort) -> Done<u32> {
    let object = this_held(engine, call, sort)?;
    Ok(match inside(engine, object, 0) {
        Value::Number(id) => numbers::to_u32(id),
        _ => TOP,
    })
}

fn wanted_origin(engine: &mut Engine, options: Value) -> Done<String> {
    let text = match options {
        Value::Undefined => "/".into(),
        Value::Object(_) => match option(engine, options, "targetOrigin")? {
            Value::Undefined => "/".into(),
            wanted => text_of(engine, wanted)?,
        },
        wanted => text_of(engine, wanted)?,
    };
    match text.as_str() {
        "*" => Ok(text),
        "/" => Ok(page(engine).origin()),
        _ if text.contains(':') => Ok(Parts::of(&text).origin()),
        _ => Err(fail(engine, "SyntaxError", "This is not an origin")),
    }
}

fn mail(
    engine: &mut Engine,
    (to, port): (u32, Option<u32>),
    wanted: String,
    data: Value,
    moved: Value,
) -> Done<()> {
    let list = if moved.is_nothing() {
        Vec::new()
    } else {
        engine.list_from(moved)?
    };
    let mut ports: Vec<(ObjectRef, u32)> = Vec::new();
    let mut buffers = Vec::new();
    for value in list {
        let Value::Object(object) = value else {
            return Err(fail(engine, "DataCloneError", "This can't be moved"));
        };
        if matches!(engine.heap.object(object).kind, Kind::Buffer(_)) {
            buffers.push(object);
            continue;
        }
        let is_known = ports.iter().any(|(known, _)| *known == object);
        let is_port = sort_of(engine, object) == Some(Sort::MessagePort);
        if !is_port || is_known || !matches!(inside(engine, object, PEER), Value::Object(_)) {
            return Err(fail(engine, "DataCloneError", "This can't be moved"));
        }
        ports.push((object, page(engine).family.new_number()));
    }
    let parcel = pack(engine, data, &ports)?;
    for (port, number) in ports {
        if let Value::Object(peer) = inside(engine, port, PEER) {
            set_inside(engine, peer, PEER, Value::Number(number.into()));
            world(engine).far_ports.insert(number, (peer, to));
        }
        set_inside(engine, port, PEER, Value::Null);
        set_inside(engine, port, IS_CLOSED, Value::Bool(true));
    }
    for buffer in buffers {
        engine.detach(buffer);
    }
    let page = page(engine);
    let origin = page.origin();
    let from = page.family.id;
    page.family.post(Mail {
        to,
        from,
        origin,
        wanted,
        port,
        parcel: Rc::new(parcel),
    });
    Ok(())
}

pub fn post_far(engine: &mut Engine, port: u32, call: &Call) -> Done<()> {
    let Some((_, to)) = world(engine).far_ports.get(&port).copied() else {
        return Ok(());
    };
    let (data, options) = (engine.argument(call, 0), engine.argument(call, 1));
    let moved = if matches!(options, Value::Object(_)) && !engine.is_array(options)? {
        option(engine, options, "transfer")?
    } else {
        options
    };
    mail(engine, (to, Some(port)), "*".into(), data, moved)
}

pub fn receive(engine: &mut Engine, mail: &Mail) -> Done<()> {
    let target = match mail.port {
        None => engine.global,
        Some(port) => match world(engine).far_ports.get(&port) {
            Some((target, from)) if *from == mail.from => *target,
            _ => return Ok(()),
        },
    };
    let mut ports = Vec::new();
    for number in mail.parcel.ports() {
        let values = Vec::from([Value::Number((*number).into()), Value::Bool(false)]);
        let port = held(engine, Sort::MessagePort, values);
        engine.keep(&[Value::Object(port)]);
        world(engine).far_ports.insert(*number, (port, mail.from));
        ports.push(Value::Object(port));
    }
    let data = mail.parcel.open(engine, &ports)?;
    engine.keep(&[data]);
    let is_port = mail.port.is_some();
    let origin = string(engine, if is_port { "" } else { &mail.origin });
    let source = if is_port {
        Value::Null
    } else {
        window_of(engine, mail.from)
    };
    let given = [
        ("data", data),
        ("origin", origin),
        ("source", source),
        ("ports", engine.array(ports)),
    ];
    timers::later_event(engine, target, Sort::MessageEvent, "message", &given);
    Ok(())
}

fn go(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let id = id_of(engine, call, sort)?;
    let target = super::text_argument(engine, call, 0)?;
    let base = page(engine).address.clone();
    if let Some(address) = join(&base, &target) {
        world(engine).actions.push(Action::Navigate(id, address));
    }
    Ok(Value::Undefined)
}

#[expect(clippy::unnecessary_wraps)]
const fn nothing(_: &mut Engine, _: &Call) -> Done<Value> {
    Ok(Value::Undefined)
}

#[expect(clippy::unnecessary_wraps)]
const fn itself(_: &mut Engine, call: &Call) -> Done<Value> {
    Ok(call.this)
}

fn closed_to_us(engine: &mut Engine, _: &Call) -> Done<Value> {
    Err(fail(
        engine,
        "SecurityError",
        "A page can not look inside another page",
    ))
}

pub static WINDOW: &[Native] = &[
    method("postMessage", 1, |e, c| {
        let to = id_of(e, c, Sort::WindowProxy)?;
        let (data, options) = (e.argument(c, 0), e.argument(c, 1));
        let wanted = wanted_origin(e, options)?;
        let moved = match options {
            Value::Object(_) => option(e, options, "transfer")?,
            _ => e.argument(c, 2),
        };
        mail(e, (to, None), wanted, data, moved)?;
        Ok(Value::Undefined)
    }),
    method("get window", 0, itself),
    method("get self", 0, itself),
    method("get frames", 0, itself),
    method("get top", 0, |e, _| Ok(window_of(e, TOP))),
    method("get parent", 0, |e, c| {
        let id = id_of(e, c, Sort::WindowProxy)?;
        let family = &page(e).family;
        let to = if family.frame_of(id).is_some() {
            family.id
        } else {
            TOP
        };
        Ok(window_of(e, to))
    }),
    method("get opener", 0, |_, _| Ok(Value::Null)),
    method("get length", 0, |_, _| Ok(Value::Number(0.0))),
    method("get closed", 0, |_, _| Ok(Value::Bool(false))),
    method("focus", 0, nothing),
    method("blur", 0, nothing),
    method("close", 0, nothing),
    method("get location", 0, |e, c| {
        let id = id_of(e, c, Sort::WindowProxy)?;
        let values = Vec::from([Value::Number(id.into())]);
        Ok(Value::Object(held(e, Sort::LocationProxy, values)))
    }),
    method("set location", 1, |e, c| go(e, c, Sort::WindowProxy)),
    method("get document", 0, closed_to_us),
];

pub static LOCATION: &[Native] = &[
    method("set href", 1, |e, c| go(e, c, Sort::LocationProxy)),
    method("get href", 0, closed_to_us),
    method("replace", 1, |e, c| go(e, c, Sort::LocationProxy)),
    method("assign", 1, |e, c| go(e, c, Sort::LocationProxy)),
];

pub static FRAME: &[Native] = &[
    method("get contentWindow", 0, |e, c| {
        let id = this_node(e, c)?;
        if !super::nodes::is_connected(super::document(e), id) {
            return Ok(Value::Null);
        }
        Ok(window_in(e, id))
    }),
    method("get contentDocument", 0, |_, _| Ok(Value::Null)),
    method("getSVGDocument", 0, |_, _| Ok(Value::Null)),
];
