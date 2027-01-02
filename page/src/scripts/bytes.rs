use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::letters::Letters;
use choscormobile_script::object::Kind;
use choscormobile_script::{Call, Done, Engine, Native, method, numbers};

use super::classes::Sort;
use super::{
    count, events, fail, held, inside, option, set_inside, sort_of, string, text_of, this_held,
    timers,
};
use crate::tab::reading;

const SIZE: usize = 0;
const TYPE: usize = 1;
const NAME: usize = 2;

fn is_blob(engine: &Engine, object: ObjectRef) -> bool {
    sort_of(engine, object).is_some_and(|sort| sort.is_a(Sort::Blob))
}

fn buffer_of(engine: &Engine, blob: ObjectRef) -> Value {
    let is_file = sort_of(engine, blob) == Some(Sort::File);
    inside(engine, blob, if is_file { 5 } else { 2 })
}

pub fn of_blob(engine: &mut Engine, value: Value) -> Option<(Vec<u8>, String)> {
    let blob = value.object().filter(|object| is_blob(engine, *object))?;
    let buffer = buffer_of(engine, blob);
    let data = engine.view_bytes(buffer).ok()?;
    let kind = inside(engine, blob, TYPE);
    Some((data, text_of(engine, kind).ok()?))
}

pub fn file_name(engine: &mut Engine, value: Value) -> Option<String> {
    let blob = value.object().filter(|object| is_blob(engine, *object))?;
    if sort_of(engine, blob) != Some(Sort::File) {
        return Some("blob".into());
    }
    let name = inside(engine, blob, NAME);
    text_of(engine, name).ok()
}

pub fn new_blob(engine: &mut Engine, data: Vec<u8>, kind: &str) -> Value {
    let size = count(data.len());
    let buffer = Value::Object(engine.buffer(data));
    let kind = string(engine, kind);
    Value::Object(held(engine, Sort::Blob, Vec::from([size, kind, buffer])))
}

fn new_file(engine: &mut Engine, from: ObjectRef, name: &str, changed: f64) -> Value {
    let name = string(engine, name);
    let none = string(engine, "");
    let values = Vec::from([
        inside(engine, from, SIZE),
        inside(engine, from, TYPE),
        name,
        Value::Number(changed),
        none,
        buffer_of(engine, from),
    ]);
    Value::Object(held(engine, Sort::File, values))
}

pub fn as_file(engine: &mut Engine, blob: ObjectRef, name: Option<&str>) -> Value {
    if sort_of(engine, blob) == Some(Sort::File) && name.is_none() {
        return Value::Object(blob);
    }
    let now = (engine.clock)(engine);
    new_file(engine, blob, name.unwrap_or("blob"), now)
}

pub fn is_buffer(engine: &Engine, value: Value) -> bool {
    value.object().is_some_and(|object| {
        matches!(
            engine.heap.object(object).kind,
            Kind::Buffer(_) | Kind::View(_) | Kind::Data(_)
        )
    })
}

pub fn construct(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let parts = engine.argument(call, 0);
    let options = engine.argument(call, if sort == Sort::File { 2 } else { 1 });
    let mut data = Vec::new();
    if parts != Value::Undefined {
        if parts.object().is_none() {
            return Err(engine.wrong("The parts are not a list"));
        }
        engine.each(parts, |engine, part| {
            if let Some((more, _)) = of_blob(engine, part) {
                data.extend(more);
            } else if is_buffer(engine, part) {
                data.extend(engine.view_bytes(part)?);
            } else {
                data.extend(text_of(engine, part)?.into_bytes());
            }
            if !engine.heap.has_room(data.len()) {
                return Err(engine.wrong("The Blob is too large"));
            }
            Ok(true)
        })?;
    }
    let kind = match option(engine, options, "type")? {
        Value::Undefined => String::new(),
        kind => text_of(engine, kind)?,
    };
    let blob = new_blob(engine, data, &tidy_kind(&kind));
    if sort == Sort::Blob {
        return Ok(blob);
    }
    let name = super::text_argument(engine, call, 1)?;
    let changed = match option(engine, options, "lastModified")? {
        Value::Undefined => (engine.clock)(engine),
        changed => engine.to_whole(changed)?,
    };
    match blob {
        Value::Object(blob) => Ok(new_file(engine, blob, &name, changed)),
        blob => Ok(blob),
    }
}

fn tidy_kind(kind: &str) -> String {
    if kind.chars().all(|letter| (' '..='~').contains(&letter)) {
        kind.to_ascii_lowercase()
    } else {
        String::new()
    }
}

fn this_blob(engine: &mut Engine, call: &Call) -> Done<(Vec<u8>, String)> {
    match of_blob(engine, call.this) {
        Some(found) => Ok(found),
        None => Err(engine.wrong("Illegal invocation")),
    }
}

pub fn promised(engine: &mut Engine, value: Value) -> Done<Value> {
    let promise = engine.new_promise();
    engine.keep(&[Value::Object(promise), value]);
    engine.resolve(promise, value)?;
    Ok(Value::Object(promise))
}

pub fn as_text(engine: &mut Engine, data: &[u8]) -> Value {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    string(engine, &String::from_utf8_lossy(data))
}

pub static BLOB: &[Native] = &[
    method("slice", 0, |e, c| {
        let (data, _) = this_blob(e, c)?;
        let length = numbers::from_usize(data.len());
        let (start, end) = (e.argument(c, 0), e.argument(c, 1));
        let start = e.place_in(start, length, 0.0)?;
        let end = e.place_in(end, length, length)?;
        let kind = match e.argument(c, 2) {
            Value::Undefined => String::new(),
            kind => text_of(e, kind)?,
        };
        let range = numbers::to_usize(start)..numbers::to_usize(end.max(start));
        let part = data.get(range).unwrap_or_default().to_vec();
        Ok(new_blob(e, part, &tidy_kind(&kind)))
    }),
    method("text", 0, |e, c| {
        let (data, _) = this_blob(e, c)?;
        let text = as_text(e, &data);
        promised(e, text)
    }),
    method("arrayBuffer", 0, |e, c| {
        let (data, _) = this_blob(e, c)?;
        let buffer = e.buffer(data);
        promised(e, Value::Object(buffer))
    }),
    method("bytes", 0, |e, c| {
        let (data, _) = this_blob(e, c)?;
        let bytes = e.byte_array(data);
        promised(e, bytes)
    }),
    method("stream", 0, |e, c| {
        let (data, _) = this_blob(e, c)?;
        Ok(super::streams::of_bytes(e, data))
    }),
];

const STATE: usize = 0;
const RESULT: usize = 1;
const PROBLEM: usize = 2;
const TIMER: usize = 3;

pub fn new_reader(engine: &mut Engine) -> Value {
    let values = [Value::Number(0.0), Value::Null, Value::Null, Value::Null];
    Value::Object(held(engine, Sort::FileReader, Vec::from(values)))
}

fn start(
    engine: &mut Engine,
    call: &Call,
    make: fn(&mut Engine, Vec<u8>, &str) -> Value,
) -> Done<Value> {
    let reader = this_held(engine, call, Sort::FileReader)?;
    if inside(engine, reader, STATE) == Value::Number(1.0) {
        return Err(fail(engine, "InvalidStateError", "The reader is busy"));
    }
    let blob = engine.argument(call, 0);
    let Some((data, kind)) = of_blob(engine, blob) else {
        return Err(engine.wrong("The argument is not a Blob"));
    };
    let size = count(data.len());
    let result = make(engine, data, &kind);
    set_inside(engine, reader, STATE, Value::Number(1.0));
    set_inside(engine, reader, RESULT, Value::Null);
    let work = engine.native(&FINISH, &[Value::Object(reader), result, size]);
    let timer = timers::add(engine, Value::Object(work), Vec::new(), 0.0, false);
    set_inside(engine, reader, TIMER, Value::Number(timer.into()));
    Ok(Value::Undefined)
}

static FINISH: Native = method("", 0, |e, c| {
    let (Value::Object(reader), result, size) = (e.data(c, 0), e.data(c, 1), e.data(c, 2)) else {
        return Ok(Value::Undefined);
    };
    tell(e, reader, "loadstart", size)?;
    set_inside(e, reader, STATE, Value::Number(2.0));
    set_inside(e, reader, RESULT, result);
    tell(e, reader, "progress", size)?;
    tell(e, reader, "load", size)?;
    if inside(e, reader, STATE) == Value::Number(2.0) {
        tell(e, reader, "loadend", size)?;
    }
    Ok(Value::Undefined)
});

pub fn tell(engine: &mut Engine, target: ObjectRef, name: &str, size: Value) -> Done<()> {
    let given = [
        ("lengthComputable", Value::Bool(size != Value::Number(0.0))),
        ("loaded", size),
        ("total", size),
    ];
    let event = events::new(engine, Sort::ProgressEvent, name, (false, false), &given);
    events::dispatch(engine, target, event)?;
    Ok(())
}

pub static READER: &[Native] = &[
    method("readAsText", 1, |e, c| {
        let charset = match e.argument(c, 1) {
            Value::Undefined => None,
            name => Some(text_of(e, name)?),
        };
        if charset.as_deref().is_none_or(is_utf8) {
            return start(e, c, |e, data, _| as_text(e, &data));
        }
        start(e, c, |e, data, kind| {
            let charset = kind.split_once("charset=").map(|(_, name)| name);
            string(e, &reading::read(&data, charset))
        })
    }),
    method("readAsArrayBuffer", 1, |e, c| {
        start(e, c, |e, data, _| Value::Object(e.buffer(data)))
    }),
    method("readAsBinaryString", 1, |e, c| {
        start(e, c, |e, data, _| e.heap.text(Letters::narrow(&data)))
    }),
    method("readAsDataURL", 1, |e, c| {
        start(e, c, |e, data, kind| {
            let kind = if kind.is_empty() {
                "application/octet-stream"
            } else {
                kind
            };
            let text = format!("data:{kind};base64,{}", super::window::base64(&data));
            string(e, &text)
        })
    }),
    method("abort", 0, |e, c| {
        let reader = this_held(e, c, Sort::FileReader)?;
        if inside(e, reader, STATE) != Value::Number(1.0) {
            return Ok(Value::Undefined);
        }
        if let Value::Number(timer) = inside(e, reader, TIMER) {
            timers::remove(e, timer);
        }
        set_inside(e, reader, STATE, Value::Number(2.0));
        if let choscormobile_script::Thrown::Value(problem) =
            fail(e, "AbortError", "The reading was stopped")
        {
            set_inside(e, reader, PROBLEM, problem);
        }
        tell(e, reader, "abort", Value::Number(0.0))?;
        tell(e, reader, "loadend", Value::Number(0.0))?;
        Ok(Value::Undefined)
    }),
];

pub static ENCODER: &[Native] = &[
    method("get encoding", 0, |e, _| Ok(string(e, "utf-8"))),
    method("encode", 0, |e, c| {
        let text = match e.argument(c, 0) {
            Value::Undefined => String::new(),
            value => text_of(e, value)?,
        };
        Ok(e.byte_array(text.into_bytes()))
    }),
    method("encodeInto", 2, |e, c| {
        let text = super::text_argument(e, c, 0)?;
        let target = e.argument(c, 1);
        let room = e.view_bytes(target)?.len();
        let mut end = 0;
        let mut read = 0;
        for letter in text.chars() {
            if end + letter.len_utf8() > room {
                break;
            }
            end += letter.len_utf8();
            read += letter.len_utf16();
        }
        e.write_bytes(target, text.as_bytes().get(..end).unwrap_or_default())?;
        let made = e.new_object();
        e.put(made, "read", count(read))?;
        e.put(made, "written", count(end))?;
        Ok(Value::Object(made))
    }),
];

const IS_FATAL: usize = 1;
const KEEPS_MARK: usize = 2;
const LEFT: usize = 3;

fn is_utf8(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "utf-8" | "utf8" | "unicode-1-1-utf-8"
    )
}

fn encoding(name: &str) -> Option<String> {
    let name = name.trim().to_ascii_lowercase();
    if is_utf8(&name) {
        return Some("utf-8".into());
    }
    match name.as_str() {
        "latin1" | "iso-8859-1" | "ascii" | "us-ascii" | "windows-1252" => {
            Some("windows-1252".into())
        }
        "utf-16" | "utf-16le" => Some("utf-16le".into()),
        "utf-16be" => Some(name),
        _ => None,
    }
}

pub fn new_decoder(engine: &mut Engine, call: &Call) -> Done<Value> {
    let name = match engine.argument(call, 0) {
        Value::Undefined => "utf-8".into(),
        name => text_of(engine, name)?,
    };
    let Some(name) = encoding(&name) else {
        return Err(engine.out_of_range("This encoding is not known"));
    };
    let options = engine.argument(call, 1);
    let is_fatal = option(engine, options, "fatal")?;
    let keeps_mark = option(engine, options, "ignoreBOM")?;
    let name = string(engine, &name);
    let values = Vec::from([
        name,
        Value::Bool(engine.is_true(is_fatal)),
        Value::Bool(engine.is_true(keeps_mark)),
        Value::Undefined,
    ]);
    Ok(Value::Object(held(engine, Sort::TextDecoder, values)))
}

fn unfinished(data: &[u8]) -> usize {
    for back in 1..=data.len().min(3) {
        let byte = data[data.len() - back];
        if byte & 0xC0 == 0x80 {
            continue;
        }
        let length = match byte {
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => 1,
        };
        return if length > back { back } else { 0 };
    }
    0
}

pub static DECODER: &[Native] = &[method("decode", 0, |e, c| {
    let decoder = this_held(e, c, Sort::TextDecoder)?;
    let mut data = match inside(e, decoder, LEFT) {
        Value::Undefined => Vec::new(),
        left => e.view_bytes(left)?,
    };
    let is_first = data.is_empty();
    match e.argument(c, 0) {
        Value::Undefined => {}
        value => data.extend(e.view_bytes(value)?),
    }
    let options = e.argument(c, 1);
    let goes_on = option(e, options, "stream")?;
    let goes_on = e.is_true(goes_on);
    let name = inside(e, decoder, 0);
    let name = text_of(e, name)?;
    let is_wide = name.starts_with("utf-16");
    let left = match (goes_on, is_wide) {
        (true, true) => data.len() % 2,
        (true, false) if name == "utf-8" => unfinished(&data),
        _ => 0,
    };
    let rest = data.split_off(data.len() - left);
    let rest = if rest.is_empty() {
        Value::Undefined
    } else {
        e.byte_array(rest)
    };
    set_inside(e, decoder, LEFT, rest);
    let keeps_mark = inside(e, decoder, KEEPS_MARK) == Value::Bool(true);
    let is_fatal = inside(e, decoder, IS_FATAL) == Value::Bool(true);
    if is_wide {
        let units: Vec<u16> = data
            .chunks(2)
            .map(|pair| {
                let pair = [pair[0], pair.get(1).copied().unwrap_or(0)];
                if name == "utf-16be" {
                    u16::from_be_bytes(pair)
                } else {
                    u16::from_le_bytes(pair)
                }
            })
            .collect();
        let units = match units.split_first() {
            Some((0xFEFF, rest)) if !keeps_mark && is_first => rest,
            _ => &units,
        };
        return Ok(string(e, &String::from_utf16_lossy(units)));
    }
    if name != "utf-8" {
        return Ok(string(e, &reading::read(&data, Some(&name))));
    }
    let plain = if keeps_mark || !is_first {
        &*data
    } else {
        data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&data)
    };
    if is_fatal && core::str::from_utf8(plain).is_err() {
        return Err(e.wrong("The bytes are not UTF-8"));
    }
    Ok(string(e, &String::from_utf8_lossy(plain)))
})];
