use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::object::{Kind, View};
use choscormobile_script::{Call, Done, Engine, Known, Native, Thrown, method, names};

use super::classes::Sort;
use super::{fail, held, inside, set_inside, sort_of, this_held, timers};

const DEEPEST: u32 = 200;

struct Copier {
    known: BTreeMap<ObjectRef, ObjectRef>,
    depth: u32,
}

fn refused(engine: &mut Engine) -> Thrown {
    fail(engine, "DataCloneError", "The value could not be cloned")
}

enum Shape {
    Plain,
    Array,
    Error,
    Boxed(Kind),
    Pattern,
    Map,
    Set,
    Buffer(Vec<u8>),
    View(View, bool),
    Same,
    Parts(Sort),
}

fn shape(engine: &Engine, object: ObjectRef) -> Option<Shape> {
    Some(match &engine.heap.object(object).kind {
        Kind::Plain | Kind::Arguments => Shape::Plain,
        Kind::Array => Shape::Array,
        Kind::Error => Shape::Error,
        Kind::Bool(value) => Shape::Boxed(Kind::Bool(*value)),
        Kind::Number(value) => Shape::Boxed(Kind::Number(*value)),
        Kind::Text(value) => Shape::Boxed(Kind::Text(*value)),
        Kind::Big(value) => Shape::Boxed(Kind::Big(*value)),
        Kind::Date(value) => Shape::Boxed(Kind::Date(*value)),
        Kind::Pattern(_) => Shape::Pattern,
        Kind::Map(_) => Shape::Map,
        Kind::Set(_) => Shape::Set,
        Kind::Buffer(bytes) => Shape::Buffer(bytes.clone()),
        Kind::View(view) => Shape::View(**view, false),
        Kind::Data(view) => Shape::View(**view, true),
        Kind::Held(..) => {
            let sort = sort_of(engine, object)?;
            return match sort {
                sort if sort.is_a(Sort::Blob) => Some(Shape::Same),
                Sort::ImageData
                | Sort::DOMMatrix
                | Sort::DOMMatrixReadOnly
                | Sort::DOMPoint
                | Sort::DOMPointReadOnly => Some(Shape::Parts(sort)),
                _ => None,
            };
        }
        _ => return None,
    })
}

impl Copier {
    fn copy(&mut self, engine: &mut Engine, value: Value) -> Done<Value> {
        let object = match value {
            Value::Object(object) => object,
            Value::Symbol(_) => return Err(refused(engine)),
            value => return Ok(value),
        };
        if let Some(known) = self.known.get(&object) {
            return Ok(Value::Object(*known));
        }
        if self.depth > DEEPEST {
            return Err(engine.out_of_range("Maximum call stack size exceeded"));
        }
        self.depth += 1;
        let copy = self.copy_object(engine, object);
        self.depth -= 1;
        copy.map(Value::Object)
    }

    fn remember(&mut self, engine: &mut Engine, old: ObjectRef, new: ObjectRef) -> ObjectRef {
        engine.keep(&[Value::Object(new)]);
        self.known.insert(old, new);
        new
    }

    fn copy_object(&mut self, engine: &mut Engine, object: ObjectRef) -> Done<ObjectRef> {
        let Some(shape) = shape(engine, object) else {
            return Err(refused(engine));
        };
        let value = Value::Object(object);
        match shape {
            Shape::Same => Ok(object),
            Shape::Parts(sort) => {
                let is_matrix = sort.is_a(Sort::DOMMatrixReadOnly);
                let count = if is_matrix { 7 } else { 4 };
                let mut parts = Vec::new();
                for place in 0..count {
                    let part = inside(engine, object, place);
                    parts.push(self.copy(engine, part)?);
                }
                let new = held(engine, sort, parts);
                Ok(self.remember(engine, object, new))
            }
            Shape::Plain => {
                let new = engine.new_object();
                self.remember(engine, object, new);
                self.fill(engine, object, new)?;
                Ok(new)
            }
            Shape::Array => {
                let Value::Object(new) = engine.array(Vec::new()) else {
                    return Err(refused(engine));
                };
                self.remember(engine, object, new);
                let length = engine.length_of(object)?;
                engine.set(Value::Object(new), names::LENGTH, Value::Number(length))?;
                self.fill(engine, object, new)?;
                Ok(new)
            }
            Shape::Error => {
                let name = super::option(engine, value, "name")?;
                let text = super::option(engine, value, "message")?;
                let name = super::text_of(engine, name)?;
                let prototype = engine.known(known_error(&name));
                let text = Value::Text(engine.to_text(text)?);
                let new = engine.error_from(prototype, Some(text));
                Ok(self.remember(engine, object, new))
            }
            Shape::Boxed(kind) => {
                let prototype = engine.known(match kind {
                    Kind::Bool(_) => Known::Bool,
                    Kind::Number(_) => Known::Number,
                    Kind::Text(_) => Known::Text,
                    Kind::Big(_) => Known::Big,
                    _ => Known::Date,
                });
                let new = engine.heap.plain(Some(prototype), kind);
                Ok(self.remember(engine, object, new))
            }
            Shape::Pattern => {
                let source = super::option(engine, value, "source")?;
                let flags = super::option(engine, value, "flags")?;
                match engine.new_pattern(source, flags)? {
                    Value::Object(new) => Ok(self.remember(engine, object, new)),
                    _ => Err(refused(engine)),
                }
            }
            Shape::Map | Shape::Set => self.copy_table(engine, object, matches!(shape, Shape::Map)),
            Shape::Buffer(bytes) => {
                let new = engine.buffer(bytes);
                Ok(self.remember(engine, object, new))
            }
            Shape::View(view, is_data) => {
                let Value::Object(buffer) = self.copy(engine, Value::Object(view.buffer))? else {
                    return Err(refused(engine));
                };
                let view = Box::new(View { buffer, ..view });
                let prototype = engine.prototype(object)?;
                let kind = if is_data {
                    Kind::Data(view)
                } else {
                    Kind::View(view)
                };
                let new = engine.heap.plain(prototype, kind);
                Ok(self.remember(engine, object, new))
            }
        }
    }

    fn fill(&mut self, engine: &mut Engine, from: ObjectRef, to: ObjectRef) -> Done<()> {
        for key in engine.listed_keys(from)? {
            let value = engine.get(Value::Object(from), key)?;
            let value = self.copy(engine, value)?;
            engine.define_value(to, key, value, choscormobile_script::shape::Flags::ALL)?;
            engine.count_step()?;
        }
        Ok(())
    }

    fn copy_table(
        &mut self,
        engine: &mut Engine,
        from: ObjectRef,
        is_map: bool,
    ) -> Done<ObjectRef> {
        let (name, add) = if is_map {
            ("Map", "set")
        } else {
            ("Set", "add")
        };
        let global = Value::Object(engine.global);
        let class = super::option(engine, global, name)?;
        let Value::Object(new) = engine.make(class, &[])? else {
            return Err(refused(engine));
        };
        self.remember(engine, from, new);
        let mut values = Vec::new();
        engine.each(Value::Object(from), |engine, value| {
            engine.keep(&[value]);
            values.push(value);
            Ok(true)
        })?;
        for value in values {
            if let (true, Value::Object(pair)) = (is_map, value) {
                let (key, held) = (engine.at(pair, 0.0)?, engine.at(pair, 1.0)?);
                let (key, held) = (self.copy(engine, key)?, self.copy(engine, held)?);
                engine.invoke(Value::Object(new), add, &[key, held])?;
            } else {
                let value = self.copy(engine, value)?;
                engine.invoke(Value::Object(new), add, &[value])?;
            }
        }
        Ok(new)
    }
}

fn known_error(name: &str) -> Known {
    match name {
        "TypeError" => Known::TypeError,
        "RangeError" => Known::RangeError,
        "SyntaxError" => Known::SyntaxError,
        "ReferenceError" => Known::ReferenceError,
        "EvalError" => Known::EvalError,
        "URIError" => Known::AddressError,
        _ => Known::Error,
    }
}

fn is_port(engine: &Engine, object: ObjectRef) -> bool {
    sort_of(engine, object) == Some(Sort::MessagePort)
}

pub fn copy(engine: &mut Engine, value: Value, moved: Value) -> Done<(Value, Vec<Value>)> {
    let list = match moved {
        Value::Object(_) if !engine.is_array(moved)? => super::option(engine, moved, "transfer")?,
        moved => moved,
    };
    let list = if list.is_nothing() {
        Vec::new()
    } else {
        engine.list_from(list)?
    };
    let mut copier = Copier {
        known: BTreeMap::new(),
        depth: 0,
    };
    let mut ports = Vec::new();
    let mut buffers = Vec::new();
    for value in list {
        match value {
            Value::Object(object) if is_port(engine, object) => {
                ports.push(value);
                copier.known.insert(object, object);
            }
            Value::Object(object)
                if matches!(engine.heap.object(object).kind, Kind::Buffer(_))
                    && !copier.known.contains_key(&object) =>
            {
                let new = engine.buffer(Vec::new());
                copier.remember(engine, object, new);
                buffers.push((object, new));
            }
            _ => return Err(refused(engine)),
        }
    }
    let copy = copier.copy(engine, value)?;
    for (old, new) in buffers {
        let bytes = engine.detach(old);
        engine.heap.object_mut(new).kind = Kind::Buffer(bytes);
    }
    Ok((copy, ports))
}

pub static CLONE: &[Native] = &[method("structuredClone", 1, |e, c| {
    if c.count == 0 {
        return Err(e.wrong("1 argument required, but fewer are present"));
    }
    let (value, options) = (e.argument(c, 0), e.argument(c, 1));
    copy(e, value, options).map(|(value, _)| value)
})];

pub const PEER: usize = 0;
pub const IS_CLOSED: usize = 1;

pub fn new_channel(engine: &mut Engine) -> Value {
    let one = held(
        engine,
        Sort::MessagePort,
        Vec::from([Value::Null, Value::Bool(false)]),
    );
    let values = Vec::from([Value::Object(one), Value::Bool(false)]);
    let two = held(engine, Sort::MessagePort, values);
    set_inside(engine, one, PEER, Value::Object(two));
    let ports = Vec::from([Value::Object(one), Value::Object(two)]);
    Value::Object(held(engine, Sort::MessageChannel, ports))
}

pub fn post(engine: &mut Engine, target: ObjectRef, call: &Call, from: [Value; 2]) -> Done<()> {
    let data = engine.argument(call, 0);
    let mut options = engine.argument(call, 1);
    if !matches!(options, Value::Object(_)) {
        options = engine.argument(call, 2);
    }
    let (data, ports) = copy(engine, data, options)?;
    let ports = engine.array(ports);
    let [origin, source] = from;
    let given = [
        ("data", data),
        ("origin", origin),
        ("source", source),
        ("ports", ports),
    ];
    timers::later_event(engine, target, Sort::MessageEvent, "message", &given);
    Ok(())
}

pub static PORT: &[Native] = &[
    method("postMessage", 1, |e, c| {
        let port = this_held(e, c, Sort::MessagePort)?;
        if let Value::Object(peer) = inside(e, port, PEER)
            && inside(e, peer, IS_CLOSED) == Value::Bool(false)
        {
            let none = super::string(e, "");
            post(e, peer, c, [none, Value::Null])?;
        } else if let Value::Number(far) = inside(e, port, PEER) {
            super::relatives::post_far(e, choscormobile_script::numbers::to_u32(far), c)?;
        }
        Ok(Value::Undefined)
    }),
    method("start", 0, |_, _| Ok(Value::Undefined)),
    method("close", 0, |e, c| {
        let port = this_held(e, c, Sort::MessagePort)?;
        set_inside(e, port, IS_CLOSED, Value::Bool(true));
        set_inside(e, port, PEER, Value::Null);
        Ok(Value::Undefined)
    }),
];
