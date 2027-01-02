use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method};

use super::classes::Sort;
use super::{bytes, held, inside, set_inside, sort_of, this_held};

const WAITING: usize = 0;
const IS_LOCKED: usize = 1;
const IS_CLOSED: usize = 2;
const SOURCE: usize = 3;
const PROBLEM: usize = 4;
const ASKED: usize = 5;
const CLOSED: usize = 6;

fn make(engine: &mut Engine, source: Value) -> ObjectRef {
    let (waiting, asked) = (engine.array(Vec::new()), engine.array(Vec::new()));
    let closed = Value::Object(engine.new_promise());
    let values = Vec::from([
        waiting,
        Value::Bool(false),
        Value::Bool(false),
        source,
        Value::Undefined,
        asked,
        closed,
    ]);
    held(engine, Sort::ReadableStream, values)
}

pub fn of_bytes(engine: &mut Engine, data: Vec<u8>) -> Value {
    let stream = make(engine, Value::Undefined);
    if !data.is_empty() {
        let part = engine.byte_array(data);
        if let Value::Object(waiting) = inside(engine, stream, WAITING) {
            engine.append(waiting, part);
        }
    }
    set_inside(engine, stream, IS_CLOSED, Value::Bool(true));
    Value::Object(stream)
}

fn first(engine: &mut Engine, stream: ObjectRef, list: usize) -> Done<Option<Value>> {
    let list = inside(engine, stream, list);
    match engine.invoke(list, "shift", &[])? {
        Value::Undefined => Ok(None),
        value => Ok(Some(value)),
    }
}

pub fn construct(engine: &mut Engine, call: &Call) -> Done<Value> {
    let source = engine.argument(call, 0);
    let stream = make(engine, source);
    let made = Value::Object(stream);
    engine.keep(&[made]);
    if source != Value::Undefined {
        let start = super::option(engine, source, "start")?;
        if !start.is_nothing() {
            let controller = controller(engine, stream);
            engine.call(start, source, &[controller])?;
        }
    }
    Ok(made)
}

fn controller(engine: &mut Engine, stream: ObjectRef) -> Value {
    let values = Vec::from([Value::Object(stream)]);
    Value::Object(held(engine, Sort::ReadableStreamDefaultController, values))
}

fn give(engine: &mut Engine, promise: Value, value: Value, is_done: bool) -> Done<()> {
    if let Value::Object(promise) = promise {
        let result = engine.result(value, is_done);
        engine.resolve(promise, result)?;
    }
    Ok(())
}

fn pass_on(engine: &mut Engine, stream: ObjectRef) -> Done<()> {
    loop {
        let has_waiting = length(engine, stream, WAITING)? > 0.0;
        let is_closed = inside(engine, stream, IS_CLOSED) == Value::Bool(true);
        if length(engine, stream, ASKED)? <= 0.0 || !has_waiting && !is_closed {
            break;
        }
        let Some(promise) = first(engine, stream, ASKED)? else {
            break;
        };
        engine.keep(&[promise]);
        let problem = inside(engine, stream, PROBLEM);
        if problem != Value::Undefined {
            if let Value::Object(promise) = promise {
                engine.reject(promise, problem);
            }
        } else if has_waiting {
            let part = first(engine, stream, WAITING)?.unwrap_or_default();
            give(engine, promise, part, false)?;
        } else {
            give(engine, promise, Value::Undefined, true)?;
        }
    }
    let is_empty = length(engine, stream, WAITING)? <= 0.0;
    if is_empty
        && inside(engine, stream, IS_CLOSED) == Value::Bool(true)
        && let Value::Object(closed) = inside(engine, stream, CLOSED)
    {
        engine.resolve(closed, Value::Undefined)?;
    }
    Ok(())
}

fn length(engine: &mut Engine, stream: ObjectRef, list: usize) -> Done<f64> {
    match inside(engine, stream, list) {
        Value::Object(list) => engine.length_of(list),
        _ => Ok(0.0),
    }
}

fn pull(engine: &mut Engine, stream: ObjectRef) -> Done<()> {
    let source = inside(engine, stream, SOURCE);
    if source == Value::Undefined || inside(engine, stream, IS_CLOSED) == Value::Bool(true) {
        return Ok(());
    }
    let pull = super::option(engine, source, "pull")?;
    if !pull.is_nothing() {
        let controller = controller(engine, stream);
        engine.call(pull, source, &[controller])?;
    }
    Ok(())
}

fn locked(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    let stream = this_held(engine, call, Sort::ReadableStream)?;
    if inside(engine, stream, IS_LOCKED) == Value::Bool(true) {
        return Err(engine.wrong("The stream is locked"));
    }
    set_inside(engine, stream, IS_LOCKED, Value::Bool(true));
    Ok(stream)
}

fn cancel(engine: &mut Engine, stream: ObjectRef, reason: Value) -> Done<Value> {
    let source = inside(engine, stream, SOURCE);
    let none = engine.array(Vec::new());
    set_inside(engine, stream, WAITING, none);
    let was_closed = inside(engine, stream, IS_CLOSED) == Value::Bool(true);
    set_inside(engine, stream, IS_CLOSED, Value::Bool(true));
    pass_on(engine, stream)?;
    if !was_closed && source != Value::Undefined {
        let cancel = super::option(engine, source, "cancel")?;
        if !cancel.is_nothing() {
            engine.call(cancel, source, &[reason])?;
        }
    }
    bytes::promised(engine, Value::Undefined)
}

fn reader(engine: &mut Engine, stream: ObjectRef) -> Value {
    let values = Vec::from([Value::Object(stream)]);
    Value::Object(held(engine, Sort::ReadableStreamDefaultReader, values))
}

pub static STREAM: &[Native] = &[
    method("get locked", 0, |e, c| {
        let stream = this_held(e, c, Sort::ReadableStream)?;
        Ok(inside(e, stream, IS_LOCKED))
    }),
    method("getReader", 0, |e, c| {
        let stream = locked(e, c)?;
        Ok(reader(e, stream))
    }),
    method("cancel", 0, |e, c| {
        let stream = this_held(e, c, Sort::ReadableStream)?;
        let reason = e.argument(c, 0);
        cancel(e, stream, reason)
    }),
    method("tee", 0, |e, c| {
        let stream = locked(e, c)?;
        let data = all(e, stream)?;
        let (one, two) = (of_bytes(e, data.clone()), of_bytes(e, data));
        Ok(e.array(Vec::from([one, two])))
    }),
    method("values", 0, |e, c| {
        let stream = locked(e, c)?;
        Ok(reader(e, stream))
    }),
    method("[Symbol.asyncIterator]", 0, |e, c| {
        let stream = locked(e, c)?;
        Ok(reader(e, stream))
    }),
];

fn all(engine: &mut Engine, stream: ObjectRef) -> Done<Vec<u8>> {
    let mut data = Vec::new();
    while let Some(part) = first(engine, stream, WAITING)? {
        data.extend(engine.view_bytes(part)?);
    }
    Ok(data)
}

pub fn take(engine: &mut Engine, value: Value) -> Done<Option<Vec<u8>>> {
    let Value::Object(stream) = value else {
        return Ok(None);
    };
    if sort_of(engine, stream) != Some(Sort::ReadableStream) {
        return Ok(None);
    }
    if inside(engine, stream, IS_LOCKED) == Value::Bool(true) {
        return Err(engine.wrong("The body was read already"));
    }
    set_inside(engine, stream, IS_LOCKED, Value::Bool(true));
    all(engine, stream).map(Some)
}

fn stream_of(engine: &mut Engine, call: &Call, sort: Sort) -> Done<ObjectRef> {
    let holder = this_held(engine, call, sort)?;
    match inside(engine, holder, 0) {
        Value::Object(stream) => Ok(stream),
        _ => Err(engine.wrong("The reader was released")),
    }
}

pub static STREAM_READER: &[Native] = &[
    method("read", 0, read_next),
    method("next", 0, read_next),
    method("return", 0, |e, c| {
        let stream = stream_of(e, c, Sort::ReadableStreamDefaultReader)?;
        cancel(e, stream, Value::Undefined)?;
        let result = e.result(Value::Undefined, true);
        bytes::promised(e, result)
    }),
    method("get closed", 0, |e, c| {
        let stream = stream_of(e, c, Sort::ReadableStreamDefaultReader)?;
        Ok(inside(e, stream, CLOSED))
    }),
    method("cancel", 0, |e, c| {
        let stream = stream_of(e, c, Sort::ReadableStreamDefaultReader)?;
        let reason = e.argument(c, 0);
        cancel(e, stream, reason)
    }),
    method("releaseLock", 0, |e, c| {
        let reader = this_held(e, c, Sort::ReadableStreamDefaultReader)?;
        if let Value::Object(stream) = inside(e, reader, 0) {
            set_inside(e, stream, IS_LOCKED, Value::Bool(false));
            set_inside(e, reader, 0, Value::Undefined);
        }
        Ok(Value::Undefined)
    }),
];

fn read_next(engine: &mut Engine, call: &Call) -> Done<Value> {
    let stream = stream_of(engine, call, Sort::ReadableStreamDefaultReader)?;
    let promise = Value::Object(engine.new_promise());
    engine.keep(&[promise]);
    if let Value::Object(asked) = inside(engine, stream, ASKED) {
        engine.append(asked, promise);
    }
    if length(engine, stream, WAITING)? <= 0.0 {
        pull(engine, stream)?;
    }
    pass_on(engine, stream)?;
    Ok(promise)
}

pub static STREAM_CONTROLLER: &[Native] = &[
    method("get desiredSize", 0, |_, _| Ok(Value::Number(1.0))),
    method("enqueue", 0, |e, c| {
        let stream = stream_of(e, c, Sort::ReadableStreamDefaultController)?;
        if inside(e, stream, IS_CLOSED) == Value::Bool(true) {
            return Err(e.wrong("The stream is closed"));
        }
        let part = e.argument(c, 0);
        if let Value::Object(waiting) = inside(e, stream, WAITING) {
            e.append(waiting, part);
        }
        pass_on(e, stream)?;
        Ok(Value::Undefined)
    }),
    method("close", 0, |e, c| {
        let stream = stream_of(e, c, Sort::ReadableStreamDefaultController)?;
        set_inside(e, stream, IS_CLOSED, Value::Bool(true));
        pass_on(e, stream)?;
        Ok(Value::Undefined)
    }),
    method("error", 0, |e, c| {
        let stream = stream_of(e, c, Sort::ReadableStreamDefaultController)?;
        let reason = e.argument(c, 0);
        let reason = match reason {
            Value::Undefined => match e.wrong("The stream failed") {
                Thrown::Value(reason) => reason,
                thrown => return Err(thrown),
            },
            reason => reason,
        };
        set_inside(e, stream, PROBLEM, reason);
        set_inside(e, stream, IS_CLOSED, Value::Bool(true));
        pass_on(e, stream)?;
        Ok(Value::Undefined)
    }),
];
