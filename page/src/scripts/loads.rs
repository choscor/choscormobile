use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method, numbers};

use super::classes::Sort;
use super::pairs::{self, header, header_name, header_value};
use super::{
    Action, bytes, count, events, fail, held, inside, page, set_inside, sort_of, streams, string,
    text_argument, text_of, this_held, timers, world,
};
use crate::address::{Parts, join};
use crate::digest;
use crate::tab::reading;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question {
    pub id: u32,
    pub method: String,
    pub address: String,
    pub mode: String,
    pub credentials: String,
    pub redirect: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub reason: String,
    pub address: String,
    pub kind: String,
    pub was_moved: bool,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub struct Load {
    id: u32,
    integrity: String,
    pub target: ObjectRef,
}

const RESPONSE_BASE: usize = 6;
const REQUEST_BASE: usize = 11;
const METHOD: usize = 0;
const ADDRESS: usize = 1;
const MODE: usize = 2;
const CREDENTIALS: usize = 3;
const REDIRECT: usize = 4;
const INTEGRITY: usize = 8;
const HEADERS: usize = 0;
const BODY_PART: usize = 1;
const SIGNAL: usize = 2;

type Body = (Option<Vec<u8>>, Option<String>);

fn body_of(engine: &mut Engine, value: Value) -> Done<Body> {
    if value.is_nothing() {
        return Ok((None, None));
    }
    if let Some((data, kind)) = bytes::of_blob(engine, value) {
        return Ok((Some(data), Some(kind).filter(|kind| !kind.is_empty())));
    }
    if bytes::is_buffer(engine, value) {
        return Ok((Some(engine.view_bytes(value)?), None));
    }
    if let Some(data) = streams::take(engine, value)? {
        return Ok((Some(data), None));
    }
    let sort = value.object().and_then(|object| sort_of(engine, object));
    if let (Some(object), Some(Sort::URLSearchParams)) = (value.object(), sort) {
        let query = pairs::query_of(engine, object)?;
        let kind = "application/x-www-form-urlencoded;charset=UTF-8";
        return Ok((Some(query.into_bytes()), Some(kind.into())));
    }
    if let (Some(object), Some(Sort::FormData)) = (value.object(), sort) {
        return form_body(engine, object);
    }
    let text = text_of(engine, value)?;
    Ok((
        Some(text.into_bytes()),
        Some("text/plain;charset=UTF-8".into()),
    ))
}

fn form_body(engine: &mut Engine, form: ObjectRef) -> Done<Body> {
    let split = format!("----ChoscorMobileForm{}", super::secrets::name(engine));
    let quoted = |name: &str| {
        name.replace('\n', "%0A")
            .replace('\r', "%0D")
            .replace('"', "%22")
    };
    let mut out = Vec::new();
    for (name, value) in pairs::read(engine, form)? {
        let name = quoted(&name);
        let start = format!("--{split}\r\nContent-Disposition: form-data; name=\"{name}\"");
        out.extend(start.into_bytes());
        if let Some((data, kind)) = bytes::of_blob(engine, value) {
            let file = bytes::file_name(engine, value).unwrap_or_default();
            let kind = if kind.is_empty() {
                "application/octet-stream"
            } else {
                &kind
            };
            let more = format!(
                "; filename=\"{}\"\r\nContent-Type: {kind}\r\n\r\n",
                quoted(&file)
            );
            out.extend(more.into_bytes());
            out.extend(data);
        } else {
            let text = text_of(engine, value)?;
            out.extend(format!("\r\n\r\n{text}").into_bytes());
        }
        out.extend(b"\r\n");
    }
    out.extend(format!("--{split}--\r\n").into_bytes());
    Ok((
        Some(out),
        Some(format!("multipart/form-data; boundary={split}")),
    ))
}

fn holder(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, usize)> {
    if let Value::Object(object) = call.this {
        match sort_of(engine, object) {
            Some(Sort::Response) => return Ok((object, RESPONSE_BASE)),
            Some(Sort::Request) => return Ok((object, REQUEST_BASE)),
            _ => {}
        }
    }
    Err(engine.wrong("Illegal invocation"))
}

fn is_read(engine: &Engine, object: ObjectRef, base: usize) -> bool {
    match inside(engine, object, base + BODY_PART) {
        Value::Object(body) => inside(engine, body, 1) == Value::Bool(true),
        _ => false,
    }
}

fn body_kind(engine: &mut Engine, object: ObjectRef, base: usize) -> Done<String> {
    let Value::Object(headers) = inside(engine, object, base + HEADERS) else {
        return Ok(String::new());
    };
    Ok(header(engine, headers, "content-type")?.unwrap_or_default())
}

fn consume(
    engine: &mut Engine,
    call: &Call,
    make: fn(&mut Engine, Vec<u8>, &str) -> Done<Value>,
) -> Done<Value> {
    let (object, base) = holder(engine, call)?;
    let promise = engine.new_promise();
    engine.keep(&[Value::Object(promise)]);
    let body = inside(engine, object, base + BODY_PART);
    let result = streams::take(engine, body).and_then(|data| {
        let kind = body_kind(engine, object, base)?;
        make(engine, data.unwrap_or_default(), &kind)
    });
    settle(engine, promise, result)?;
    Ok(Value::Object(promise))
}

fn settle(engine: &mut Engine, promise: ObjectRef, result: Done<Value>) -> Done<()> {
    match result {
        Ok(value) => engine.resolve(promise, value),
        Err(Thrown::Value(problem)) => {
            engine.reject(promise, problem);
            Ok(())
        }
        Err(thrown) => Err(thrown),
    }
}

pub static BODY: &[Native] = &[
    method("get headers", 0, |e, c| {
        let (object, base) = holder(e, c)?;
        Ok(inside(e, object, base + HEADERS))
    }),
    method("get body", 0, |e, c| {
        let (object, base) = holder(e, c)?;
        Ok(inside(e, object, base + BODY_PART))
    }),
    method("get bodyUsed", 0, |e, c| {
        let (object, base) = holder(e, c)?;
        Ok(Value::Bool(is_read(e, object, base)))
    }),
    method("text", 0, |e, c| {
        consume(e, c, |e, data, _| Ok(bytes::as_text(e, &data)))
    }),
    method("json", 0, |e, c| {
        consume(e, c, |e, data, _| {
            let text = bytes::as_text(e, &data);
            let text = e.letters(text)?;
            e.parse_json(&text)
        })
    }),
    method("arrayBuffer", 0, |e, c| {
        consume(e, c, |e, data, _| Ok(Value::Object(e.buffer(data))))
    }),
    method("bytes", 0, |e, c| {
        consume(e, c, |e, data, _| Ok(e.byte_array(data)))
    }),
    method("blob", 0, |e, c| {
        consume(e, c, |e, data, kind| Ok(bytes::new_blob(e, data, kind)))
    }),
    method("formData", 0, |e, c| {
        consume(e, c, |e, data, kind| {
            if !kind.starts_with("application/x-www-form-urlencoded") {
                return Err(e.wrong("This body can't be read as a form"));
            }
            let found = pairs::pairs_in(&String::from_utf8_lossy(&data));
            let form = pairs::make_of_texts(e, Sort::FormData, &found);
            Ok(Value::Object(form))
        })
    }),
    method("clone", 0, |e, c| {
        let (object, base) = holder(e, c)?;
        if is_read(e, object, base) {
            return Err(e.wrong("The body was read already"));
        }
        let sort = sort_of(e, object).unwrap_or(Sort::Response);
        let mut values = e
            .heap
            .object_mut(object)
            .held_mut()
            .map_or_else(Vec::new, |values| values.clone());
        if let Value::Object(headers) = values[base + HEADERS] {
            let held = pairs::read(e, headers)?;
            let copy = pairs::make(e, Sort::Headers, inside(e, headers, 0), &held);
            values[base + HEADERS] = Value::Object(copy);
        }
        if let Value::Object(_) = values[base + BODY_PART] {
            let data = streams::take(e, values[base + BODY_PART])?.unwrap_or_default();
            let again = streams::of_bytes(e, data.clone());
            set_inside(e, object, base + BODY_PART, again);
            values[base + BODY_PART] = streams::of_bytes(e, data);
        }
        Ok(Value::Object(held(e, sort, values)))
    }),
];

fn add_kind(engine: &mut Engine, headers: ObjectRef, kind: Option<String>) -> Done<()> {
    if let Some(kind) = kind
        && header(engine, headers, "content-type")?.is_none()
    {
        let mut held = pairs::read(engine, headers)?;
        held.push(("content-type".into(), string(engine, &kind)));
        pairs::write(engine, headers, &held);
    }
    Ok(())
}

fn body_value(engine: &mut Engine, data: Option<Vec<u8>>) -> Value {
    data.map_or(Value::Null, |data| streams::of_bytes(engine, data))
}

fn response(
    engine: &mut Engine,
    answer: &Answer,
    headers: ObjectRef,
    body: Option<Vec<u8>>,
) -> Value {
    let reason = string(engine, &answer.reason);
    let kind = string(engine, &answer.kind);
    let address = string(engine, answer.address.split('#').next().unwrap_or_default());
    let body = body_value(engine, body);
    let values = Vec::from([
        Value::Number(answer.status.into()),
        reason,
        Value::Bool((200..300).contains(&answer.status)),
        Value::Bool(answer.was_moved),
        kind,
        address,
        Value::Object(headers),
        body,
    ]);
    Value::Object(held(engine, Sort::Response, values))
}

pub fn new_response(engine: &mut Engine, body: Value, options: Value) -> Done<Value> {
    let status = match super::option(engine, options, "status")? {
        Value::Undefined => 200.0,
        status => engine.to_whole(status)?,
    };
    if !(200.0..600.0).contains(&status) {
        return Err(engine.out_of_range("The status is out of range"));
    }
    let reason = match super::option(engine, options, "statusText")? {
        Value::Undefined => String::new(),
        reason => text_of(engine, reason)?,
    };
    let given = super::option(engine, options, "headers")?;
    let headers = pairs::new_headers(engine, given)?;
    let (data, kind) = body_of(engine, body)?;
    let status = u16::try_from(numbers::to_u32(status)).unwrap_or(200);
    if data.is_some() && matches!(status, 204 | 205 | 304) {
        return Err(engine.wrong("This status has no body"));
    }
    add_kind(engine, headers, kind)?;
    let answer = Answer {
        status,
        reason,
        kind: "default".into(),
        ..Answer::default()
    };
    Ok(response(engine, &answer, headers, data))
}

pub static RESPONSES: &[Native] = &[
    method("json", 1, |e, c| {
        let (value, options) = (e.argument(c, 0), e.argument(c, 1));
        let text = e.json_text(value, Value::Undefined, Value::Undefined)?;
        if text == Value::Undefined {
            return Err(e.wrong("This value has no JSON text"));
        }
        let made = new_response(e, text, options)?;
        if let Value::Object(object) = made
            && let Value::Object(headers) = inside(e, object, RESPONSE_BASE + HEADERS)
        {
            let given = super::option(e, options, "headers")?;
            let given = pairs::new_headers(e, given)?;
            if header(e, given, "content-type")?.is_none() {
                let mut all = pairs::read(e, headers)?;
                all.retain(|(name, _)| name != "content-type");
                all.push(("content-type".into(), string(e, "application/json")));
                pairs::write(e, headers, &all);
            }
        }
        Ok(made)
    }),
    method("error", 0, |e, _| {
        let headers = pairs::make_of_texts(e, Sort::Headers, &[]);
        pairs::lock(e, headers);
        let answer = Answer {
            kind: "error".into(),
            ..Answer::default()
        };
        Ok(response(e, &answer, headers, None))
    }),
    method("redirect", 1, |e, c| {
        let target = text_argument(e, c, 0)?;
        let base = page(e).address.clone();
        let Some(address) = join(&base, &target) else {
            return Err(e.wrong("Invalid URL"));
        };
        let status = match e.argument(c, 1) {
            Value::Undefined => 302,
            status => numbers::to_u32(e.to_number(status)?),
        };
        if !matches!(status, 301 | 302 | 303 | 307 | 308) {
            return Err(e.out_of_range("This status doesn't redirect"));
        }
        let given = [("location".into(), address)];
        let headers = pairs::make_of_texts(e, Sort::Headers, &given);
        pairs::lock(e, headers);
        let answer = Answer {
            status: u16::try_from(status).unwrap_or(302),
            kind: "default".into(),
            ..Answer::default()
        };
        Ok(response(e, &answer, headers, None))
    }),
];

fn tidy_method(engine: &mut Engine, name: &str) -> Done<String> {
    header_name(engine, name)?;
    let upper = name.to_ascii_uppercase();
    if matches!(upper.as_str(), "CONNECT" | "TRACE" | "TRACK") {
        return Err(engine.wrong("This method is not allowed"));
    }
    let is_known = matches!(
        upper.as_str(),
        "GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "OPTIONS"
    );
    Ok(if is_known { upper } else { name.into() })
}

pub fn new_request(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    let (input, options) = (engine.argument(call, 0), engine.argument(call, 1));
    if call.count == 0 {
        return Err(engine.wrong("1 argument required, but fewer are present"));
    }
    let from = input
        .object()
        .filter(|object| sort_of(engine, *object) == Some(Sort::Request));
    let mut texts: Vec<String> = Vec::new();
    for (place, (name, other)) in [
        ("method", "GET"),
        ("url", ""),
        ("mode", "cors"),
        ("credentials", "same-origin"),
        ("redirect", "follow"),
        ("cache", "default"),
        ("referrer", "about:client"),
        ("referrerPolicy", ""),
        ("integrity", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let given = if name == "url" {
            Value::Undefined
        } else {
            super::option(engine, options, name)?
        };
        let given = match (given, from) {
            (Value::Undefined, Some(from)) => inside(engine, from, place),
            (given, _) => given,
        };
        texts.push(match given {
            Value::Undefined => other.into(),
            given => text_of(engine, given)?,
        });
    }
    texts[METHOD] = tidy_method(engine, &texts[METHOD])?;
    if from.is_none() {
        let target = text_of(engine, input)?;
        let base = page(engine).address.clone();
        let address = join(&base, &target).filter(|address| {
            let parts = Parts::of(address);
            parts.user.is_empty() && (!parts.host.is_empty() || !parts.has_place)
        });
        let Some(address) = address else {
            return Err(engine.wrong("Failed to parse URL"));
        };
        texts[ADDRESS] = address;
    }
    let given = super::option(engine, options, "headers")?;
    let given = match (given, from) {
        (Value::Undefined, Some(from)) => inside(engine, from, REQUEST_BASE + HEADERS),
        (given, _) => given,
    };
    let headers = pairs::new_headers(engine, given)?;
    let given = super::option(engine, options, "body")?;
    let (data, kind) = match (given, from) {
        (Value::Undefined, Some(from)) => {
            let body = inside(engine, from, REQUEST_BASE + BODY_PART);
            (streams::take(engine, body)?, None)
        }
        (given, _) => body_of(engine, given)?,
    };
    if data.is_some() && matches!(texts[METHOD].as_str(), "GET" | "HEAD") {
        return Err(engine.wrong("Request with GET/HEAD method cannot have body"));
    }
    add_kind(engine, headers, kind)?;
    let signal = match (super::option(engine, options, "signal")?, from) {
        (Value::Undefined, Some(from)) => inside(engine, from, REQUEST_BASE + SIGNAL),
        (Value::Undefined | Value::Null, _) => Value::Object(events::new_signal(engine)),
        (signal, _) => signal,
    };
    let is_signal = signal
        .object()
        .is_some_and(|object| sort_of(engine, object) == Some(Sort::AbortSignal));
    if !is_signal {
        return Err(engine.wrong("The signal is not an AbortSignal"));
    }
    let mut values: Vec<Value> = texts.iter().map(|text| string(engine, text)).collect();
    let none = string(engine, "");
    let body = body_value(engine, data);
    values.extend([
        Value::Bool(false),
        none,
        Value::Object(headers),
        body,
        signal,
    ]);
    Ok(held(engine, Sort::Request, values))
}

pub static REQUEST: &[Native] = &[method("get signal", 0, |e, c| {
    let request = this_held(e, c, Sort::Request)?;
    Ok(inside(e, request, REQUEST_BASE + SIGNAL))
})];

pub static FETCH: &[Native] = &[method("fetch", 1, |e, c| {
    let promise = e.new_promise();
    e.keep(&[Value::Object(promise)]);
    if let Err(thrown) = fetch(e, c, promise) {
        settle(e, promise, Err(thrown))?;
    }
    Ok(Value::Object(promise))
})];

fn fetch(engine: &mut Engine, call: &Call, promise: ObjectRef) -> Done<()> {
    let request = new_request(engine, call)?;
    engine.keep(&[Value::Object(request)]);
    let Value::Object(signal) = inside(engine, request, REQUEST_BASE + SIGNAL) else {
        return Ok(());
    };
    if inside(engine, signal, 0) == Value::Bool(true) {
        return Err(Thrown::Value(inside(engine, signal, 1)));
    }
    let mut texts = Vec::new();
    for place in METHOD..=REDIRECT {
        let value = inside(engine, request, place);
        texts.push(text_of(engine, value)?);
    }
    let Value::Object(headers) = inside(engine, request, REQUEST_BASE + HEADERS) else {
        return Ok(());
    };
    let body = inside(engine, request, REQUEST_BASE + BODY_PART);
    let question = Question {
        id: 0,
        method: core::mem::take(&mut texts[METHOD]),
        address: core::mem::take(&mut texts[ADDRESS]),
        mode: core::mem::take(&mut texts[MODE]),
        credentials: core::mem::take(&mut texts[CREDENTIALS]),
        redirect: core::mem::take(&mut texts[REDIRECT]),
        headers: pairs::texts(engine, headers)?,
        body: streams::take(engine, body)?.unwrap_or_default(),
    };
    let integrity = inside(engine, request, INTEGRITY);
    let integrity = text_of(engine, integrity)?;
    let id = ask(engine, promise, question, integrity)?;
    let data = [
        Value::Number(id.into()),
        Value::Object(promise),
        Value::Object(signal),
    ];
    let work = Value::Object(engine.native(&STOP, &data));
    events::listen(engine, signal, "abort", work, 0, Value::Undefined);
    Ok(())
}

static STOP: Native = method("", 0, |e, c| {
    if let (Value::Number(id), Value::Object(promise), Value::Object(signal)) =
        (e.data(c, 0), e.data(c, 1), e.data(c, 2))
    {
        forget(e, numbers::to_u32(id));
        let reason = inside(e, signal, 1);
        e.reject(promise, reason);
    }
    Ok(Value::Undefined)
});

fn forget(engine: &mut Engine, id: u32) {
    world(engine).loads.retain(|load| load.id != id);
}

fn ask(
    engine: &mut Engine,
    target: ObjectRef,
    mut question: Question,
    integrity: String,
) -> Done<u32> {
    let world = world(engine);
    world.last_load += 1;
    let id = world.last_load;
    question.id = id;
    world.loads.push(Load {
        id,
        integrity,
        target,
    });
    let is_local = ["data:", "blob:", "about:"]
        .iter()
        .any(|start| question.address.starts_with(start));
    if is_local {
        let answer = local(engine, &question);
        let (status, body, kind) = answer.map_or_else(
            || (0, Value::Undefined, Value::Undefined),
            |(body, kind)| {
                let body = Value::Object(engine.buffer(body));
                (200, body, string(engine, &kind))
            },
        );
        let address = string(engine, &question.address);
        let data = [
            Value::Number(id.into()),
            Value::Number(status.into()),
            address,
            kind,
            body,
        ];
        let work = Value::Object(engine.native(&ANSWER, &data));
        timers::add(engine, work, Vec::new(), 0.0, false);
    } else {
        let address = Parts::of(&question.address);
        if !matches!(address.scheme.as_str(), "http" | "https") {
            forget(engine, id);
            return Err(engine.wrong("Failed to fetch"));
        }
        super::world(engine).actions.push(Action::Ask(question));
    }
    Ok(id)
}

fn local(engine: &mut Engine, question: &Question) -> Option<(Vec<u8>, String)> {
    if let Some(data) = question.address.strip_prefix("data:") {
        let data = data.split('#').next().unwrap_or_default();
        let kind = data.split(',').next().unwrap_or_default();
        let kind = kind.trim_end_matches(";base64").trim();
        let kind = if kind.is_empty() {
            "text/plain;charset=US-ASCII"
        } else {
            kind
        };
        return Some((crate::page::data_of(data)?, kind.into()));
    }
    let (kind, data) = page(engine).files.get(&question.address)?;
    Some((data.to_vec(), kind.clone()))
}

static ANSWER: Native = method("", 0, |e, c| {
    let (Value::Number(id), Value::Number(status)) = (e.data(c, 0), e.data(c, 1)) else {
        return Ok(Value::Undefined);
    };
    let (address, kind, body) = (e.data(c, 2), e.data(c, 3), e.data(c, 4));
    let answer = if status == 0.0 {
        None
    } else {
        let body = e.view_bytes(body)?;
        let kind = text_of(e, kind)?;
        Some(Answer {
            status: 200,
            reason: "OK".into(),
            address: text_of(e, address)?,
            kind: "basic".into(),
            was_moved: false,
            headers: Vec::from([
                ("content-type".into(), kind),
                ("content-length".into(), format!("{}", body.len())),
            ]),
            body,
        })
    };
    answered(e, numbers::to_u32(id), answer)?;
    Ok(Value::Undefined)
});

pub fn answered(engine: &mut Engine, id: u32, answer: Option<Answer>) -> Done<()> {
    let loads = &mut world(engine).loads;
    let Some(place) = loads.iter().position(|load| load.id == id) else {
        return Ok(());
    };
    let Load {
        target, integrity, ..
    } = loads.remove(place);
    let answer = answer.filter(|answer| digest::is_intact(&integrity, &answer.body));
    engine.keep(&[Value::Object(target)]);
    if sort_of(engine, target) == Some(Sort::XMLHttpRequest) {
        return finish(engine, target, answer);
    }
    let Some(mut answer) = answer else {
        let problem = Err(engine.wrong("Failed to fetch"));
        return settle(engine, target, problem);
    };
    let headers = pairs::make_of_texts(engine, Sort::Headers, &answer.headers);
    pairs::lock(engine, headers);
    let body = core::mem::take(&mut answer.body);
    if answer.kind == "opaque" {
        answer.status = 0;
        answer.address.clear();
    }
    let has_body = answer.kind != "opaque" && !matches!(answer.status, 204 | 205 | 304);
    let made = response(engine, &answer, headers, has_body.then_some(body));
    engine.resolve(target, made)
}

const STATE: usize = 0;
const X_STATUS: usize = 1;
const X_REASON: usize = 2;
const X_ADDRESS: usize = 3;
const X_UPLOAD: usize = 4;
const X_HEADERS: usize = 5;
const X_DATA: usize = 6;
const X_KIND: usize = 7;
const X_TIMEOUT: usize = 8;
const X_CREDENTIALS: usize = 9;
const X_METHOD: usize = 10;
const X_TARGET: usize = 11;
const X_SENT: usize = 12;
const X_LOAD: usize = 13;
const X_MIME: usize = 14;
const X_TIMER: usize = 15;
const X_RESULT: usize = 16;

pub fn new_loader(engine: &mut Engine) -> Value {
    let none = string(engine, "");
    let upload = Value::Object(held(engine, Sort::XMLHttpRequestUpload, Vec::new()));
    let values = Vec::from([
        Value::Number(0.0),
        Value::Number(0.0),
        none,
        none,
        upload,
        Value::Null,
        Value::Undefined,
        none,
        Value::Number(0.0),
        Value::Bool(false),
        none,
        none,
        Value::Undefined,
        Value::Number(0.0),
        Value::Undefined,
        Value::Number(0.0),
        Value::Undefined,
    ]);
    Value::Object(held(engine, Sort::XMLHttpRequest, values))
}

fn this_loader(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    this_held(engine, call, Sort::XMLHttpRequest)
}

fn wrong_state(engine: &mut Engine) -> Thrown {
    fail(
        engine,
        "InvalidStateError",
        "The object is in an invalid state",
    )
}

fn wrong_method(engine: &mut Engine, name: &str) -> Thrown {
    let is_refused = header_name(engine, name).is_ok();
    let problem = if is_refused {
        "SecurityError"
    } else {
        "SyntaxError"
    };
    fail(engine, problem, "This method is not allowed")
}

fn clear(engine: &mut Engine, loader: ObjectRef) {
    let none = string(engine, "");
    for (place, value) in [
        (X_STATUS, Value::Number(0.0)),
        (X_REASON, none),
        (X_ADDRESS, none),
        (X_HEADERS, Value::Null),
        (X_DATA, Value::Undefined),
        (X_RESULT, Value::Undefined),
    ] {
        set_inside(engine, loader, place, value);
    }
    if let Value::Number(id) = inside(engine, loader, X_LOAD) {
        forget(engine, numbers::to_u32(id));
    }
    if let Value::Number(timer) = inside(engine, loader, X_TIMER) {
        timers::remove(engine, timer);
    }
}

fn change(engine: &mut Engine, loader: ObjectRef, state: f64) -> Done<()> {
    set_inside(engine, loader, STATE, Value::Number(state));
    events::fire(engine, loader, "readystatechange", false)?;
    Ok(())
}

fn is_sent(engine: &Engine, loader: ObjectRef) -> bool {
    inside(engine, loader, X_LOAD) != Value::Number(0.0)
}

fn fail_loader(engine: &mut Engine, loader: ObjectRef, name: &str) -> Done<()> {
    clear(engine, loader);
    set_inside(engine, loader, X_LOAD, Value::Number(0.0));
    change(engine, loader, 4.0)?;
    let none = Value::Number(0.0);
    if let Value::Object(upload) = inside(engine, loader, X_UPLOAD) {
        bytes::tell(engine, upload, name, none)?;
        bytes::tell(engine, upload, "loadend", none)?;
    }
    bytes::tell(engine, loader, name, none)?;
    bytes::tell(engine, loader, "loadend", none)
}

static TIME_OUT: Native = method("", 0, |e, c| {
    if let Value::Object(loader) = e.data(c, 0) {
        fail_loader(e, loader, "timeout")?;
    }
    Ok(Value::Undefined)
});

fn finish(engine: &mut Engine, loader: ObjectRef, answer: Option<Answer>) -> Done<()> {
    let Some(answer) = answer else {
        return fail_loader(engine, loader, "error");
    };
    if let Value::Number(timer) = inside(engine, loader, X_TIMER) {
        timers::remove(engine, timer);
    }
    let size = count(answer.body.len());
    if let Value::Object(upload) = inside(engine, loader, X_UPLOAD) {
        for name in ["progress", "load", "loadend"] {
            bytes::tell(engine, upload, name, Value::Number(0.0))?;
        }
    }
    let headers = pairs::make_of_texts(engine, Sort::Headers, &answer.headers);
    let reason = string(engine, &answer.reason);
    let address = string(engine, answer.address.split('#').next().unwrap_or_default());
    for (place, value) in [
        (X_STATUS, Value::Number(answer.status.into())),
        (X_REASON, reason),
        (X_ADDRESS, address),
        (X_HEADERS, Value::Object(headers)),
    ] {
        set_inside(engine, loader, place, value);
    }
    let load = inside(engine, loader, X_LOAD);
    let data = Value::Object(engine.buffer(answer.body));
    for state in [2.0, 3.0, 4.0] {
        if state > 2.0 {
            set_inside(engine, loader, X_DATA, data);
        }
        if state > 3.0 {
            set_inside(engine, loader, X_LOAD, Value::Number(0.0));
            bytes::tell(engine, loader, "progress", size)?;
        }
        change(engine, loader, state)?;
        let now = inside(engine, loader, X_LOAD);
        if state < 4.0 && now != load {
            return Ok(());
        }
    }
    if inside(engine, loader, STATE) != Value::Number(4.0) {
        return Ok(());
    }
    bytes::tell(engine, loader, "load", size)?;
    bytes::tell(engine, loader, "loadend", size)
}

fn plain(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let loader = this_loader(engine, call)?;
    Ok(inside(engine, loader, place))
}

fn answer_kind(engine: &mut Engine, loader: ObjectRef) -> Done<String> {
    let own = inside(engine, loader, X_MIME);
    if own != Value::Undefined {
        return text_of(engine, own);
    }
    match inside(engine, loader, X_HEADERS) {
        Value::Object(headers) => Ok(header(engine, headers, "content-type")?.unwrap_or_default()),
        _ => Ok(String::new()),
    }
}

fn answer_text(engine: &mut Engine, loader: ObjectRef) -> Done<Value> {
    let data = inside(engine, loader, X_DATA);
    if data == Value::Undefined {
        return Ok(string(engine, ""));
    }
    let data = engine.view_bytes(data)?;
    let kind = answer_kind(engine, loader)?.to_ascii_lowercase();
    let charset = kind.split_once("charset=").map(|(_, name)| {
        let name = name.split(';').next().unwrap_or_default();
        name.trim().trim_matches('"')
    });
    let text = reading::read(&data, Some(charset.unwrap_or("utf-8")));
    Ok(string(engine, &text))
}

fn result(engine: &mut Engine, loader: ObjectRef) -> Done<Value> {
    let kind = inside(engine, loader, X_KIND);
    let kind = text_of(engine, kind)?;
    if matches!(kind.as_str(), "" | "text") {
        return answer_text(engine, loader);
    }
    let known = inside(engine, loader, X_RESULT);
    if known != Value::Undefined {
        return Ok(known);
    }
    let data = inside(engine, loader, X_DATA);
    if inside(engine, loader, STATE) != Value::Number(4.0) || data == Value::Undefined {
        return Ok(Value::Null);
    }
    let data = engine.view_bytes(data)?;
    let made = match kind.as_str() {
        "arraybuffer" => Value::Object(engine.buffer(data)),
        "blob" => {
            let kind = answer_kind(engine, loader)?;
            bytes::new_blob(engine, data, &kind)
        }
        "json" => {
            let text = bytes::as_text(engine, &data);
            let text = engine.letters(text)?;
            match engine.parse_json(&text) {
                Ok(value) => value,
                Err(Thrown::Value(_)) => Value::Null,
                Err(thrown) => return Err(thrown),
            }
        }
        "document" => {
            let id = super::documents::parsed(engine, &String::from_utf8_lossy(&data));
            super::wrap(engine, id)
        }
        _ => Value::Null,
    };
    set_inside(engine, loader, X_RESULT, made);
    Ok(made)
}

fn send(engine: &mut Engine, loader: ObjectRef, body: Value) -> Done<()> {
    if inside(engine, loader, STATE) != Value::Number(1.0) || is_sent(engine, loader) {
        return Err(wrong_state(engine));
    }
    let Value::Object(headers) = inside(engine, loader, X_SENT) else {
        return Err(wrong_state(engine));
    };
    let (method, address) = (
        inside(engine, loader, X_METHOD),
        inside(engine, loader, X_TARGET),
    );
    let method = text_of(engine, method)?;
    let (mut data, kind) = body_of(engine, body)?;
    if matches!(method.as_str(), "GET" | "HEAD") {
        data = None;
    } else {
        add_kind(engine, headers, kind)?;
    }
    if header(engine, headers, "accept")?.is_none() {
        let mut all = pairs::read(engine, headers)?;
        all.push(("accept".into(), string(engine, "*/*")));
        pairs::write(engine, headers, &all);
    }
    let size = count(data.as_ref().map_or(0, Vec::len));
    let credentials = if inside(engine, loader, X_CREDENTIALS) == Value::Bool(true) {
        "include"
    } else {
        "same-origin"
    };
    let question = Question {
        id: 0,
        method,
        address: text_of(engine, address)?,
        mode: "cors".into(),
        credentials: credentials.into(),
        redirect: "follow".into(),
        headers: pairs::texts(engine, headers)?,
        body: data.unwrap_or_default(),
    };
    let id = match ask(engine, loader, question, String::new()) {
        Ok(id) => id,
        Err(Thrown::Value(_)) => {
            let data = [Value::Object(loader)];
            let work = Value::Object(engine.native(&FAIL, &data));
            timers::add(engine, work, Vec::new(), 0.0, false);
            return Ok(());
        }
        Err(thrown) => return Err(thrown),
    };
    set_inside(engine, loader, X_LOAD, Value::Number(id.into()));
    if let Value::Number(wait) = inside(engine, loader, X_TIMEOUT)
        && wait > 0.0
    {
        let data = [Value::Object(loader)];
        let work = Value::Object(engine.native(&TIME_OUT, &data));
        let timer = timers::add(engine, work, Vec::new(), wait, false);
        set_inside(engine, loader, X_TIMER, Value::Number(timer.into()));
    }
    bytes::tell(engine, loader, "loadstart", Value::Number(0.0))?;
    if size != Value::Number(0.0)
        && let Value::Object(upload) = inside(engine, loader, X_UPLOAD)
    {
        bytes::tell(engine, upload, "loadstart", size)?;
    }
    Ok(())
}

static FAIL: Native = method("", 0, |e, c| {
    if let Value::Object(loader) = e.data(c, 0) {
        fail_loader(e, loader, "error")?;
    }
    Ok(Value::Undefined)
});

pub static LOADER: &[Native] = &[
    method("get readyState", 0, |e, c| plain(e, c, STATE)),
    method("get status", 0, |e, c| plain(e, c, X_STATUS)),
    method("get statusText", 0, |e, c| plain(e, c, X_REASON)),
    method("get responseURL", 0, |e, c| plain(e, c, X_ADDRESS)),
    method("get upload", 0, |e, c| plain(e, c, X_UPLOAD)),
    method("get timeout", 0, |e, c| plain(e, c, X_TIMEOUT)),
    method("set timeout", 1, |e, c| {
        let loader = this_loader(e, c)?;
        let wait = super::number_argument(e, c, 0)?;
        set_inside(e, loader, X_TIMEOUT, Value::Number(wait));
        Ok(Value::Undefined)
    }),
    method("get withCredentials", 0, |e, c| plain(e, c, X_CREDENTIALS)),
    method("set withCredentials", 1, |e, c| {
        let loader = this_loader(e, c)?;
        if is_sent(e, loader) {
            return Err(wrong_state(e));
        }
        let is_on = super::bool_argument(e, c, 0);
        set_inside(e, loader, X_CREDENTIALS, Value::Bool(is_on));
        Ok(Value::Undefined)
    }),
    method("get responseType", 0, |e, c| plain(e, c, X_KIND)),
    method("set responseType", 1, |e, c| {
        let loader = this_loader(e, c)?;
        let kind = text_argument(e, c, 0)?;
        if matches!(inside(e, loader, STATE), Value::Number(state) if state >= 3.0) {
            return Err(wrong_state(e));
        }
        if matches!(
            kind.as_str(),
            "" | "arraybuffer" | "blob" | "document" | "json" | "text"
        ) {
            let kind = string(e, &kind);
            set_inside(e, loader, X_KIND, kind);
        }
        Ok(Value::Undefined)
    }),
    method("get response", 0, |e, c| {
        let loader = this_loader(e, c)?;
        result(e, loader)
    }),
    method("get responseText", 0, |e, c| {
        let loader = this_loader(e, c)?;
        let kind = inside(e, loader, X_KIND);
        if !matches!(text_of(e, kind)?.as_str(), "" | "text") {
            return Err(wrong_state(e));
        }
        answer_text(e, loader)
    }),
    method("get responseXML", 0, |_, _| Ok(Value::Null)),
    method("open", 2, |e, c| {
        let loader = this_loader(e, c)?;
        let name = text_argument(e, c, 0)?;
        let name = match tidy_method(e, &name) {
            Err(Thrown::Value(_)) => return Err(wrong_method(e, &name)),
            name => name?,
        };
        let target = text_argument(e, c, 1)?;
        let base = page(e).address.clone();
        let Some(address) = join(&base, &target) else {
            return Err(fail(e, "SyntaxError", "Invalid URL"));
        };
        if c.count > 2 && !super::bool_argument(e, c, 2) {
            let text = "A page can't wait for an answer and block everything";
            return Err(fail(e, "InvalidAccessError", text));
        }
        clear(e, loader);
        let (name, address) = (string(e, &name), string(e, &address));
        let headers = Value::Object(pairs::make_of_texts(e, Sort::Headers, &[]));
        for (place, value) in [
            (X_METHOD, name),
            (X_TARGET, address),
            (X_SENT, headers),
            (X_LOAD, Value::Number(0.0)),
        ] {
            set_inside(e, loader, place, value);
        }
        if inside(e, loader, STATE) != Value::Number(1.0) {
            change(e, loader, 1.0)?;
        }
        Ok(Value::Undefined)
    }),
    method("setRequestHeader", 2, |e, c| {
        let loader = this_loader(e, c)?;
        let Value::Object(headers) = inside(e, loader, X_SENT) else {
            return Err(wrong_state(e));
        };
        if inside(e, loader, STATE) != Value::Number(1.0) || is_sent(e, loader) {
            return Err(wrong_state(e));
        }
        let name = text_argument(e, c, 0)?;
        let value = e.argument(c, 1);
        let value = Value::Text(e.to_text(value)?);
        let (Ok(name), Ok(value)) = (header_name(e, &name), header_value(e, value)) else {
            return Err(fail(e, "SyntaxError", "This is not a header"));
        };
        let mut all = pairs::read(e, headers)?;
        if let Some((_, known)) = all.iter_mut().find(|(known, _)| *known == name) {
            let before = text_of(e, *known)?;
            *known = string(e, &format!("{before}, {value}"));
        } else {
            let value = string(e, &value);
            all.push((name, value));
        }
        pairs::write(e, headers, &all);
        Ok(Value::Undefined)
    }),
    method("send", 0, |e, c| {
        let loader = this_loader(e, c)?;
        let body = e.argument(c, 0);
        send(e, loader, body)?;
        Ok(Value::Undefined)
    }),
    method("abort", 0, |e, c| {
        let loader = this_loader(e, c)?;
        let was_sent = is_sent(e, loader);
        clear(e, loader);
        if was_sent {
            fail_loader(e, loader, "abort")?;
        }
        if inside(e, loader, STATE) == Value::Number(4.0) {
            set_inside(e, loader, STATE, Value::Number(0.0));
        }
        Ok(Value::Undefined)
    }),
    method("getResponseHeader", 1, |e, c| {
        let loader = this_loader(e, c)?;
        let name = text_argument(e, c, 0)?.to_ascii_lowercase();
        let Value::Object(headers) = inside(e, loader, X_HEADERS) else {
            return Ok(Value::Null);
        };
        let found = header(e, headers, &name)?;
        Ok(super::maybe_string(e, found.as_deref()))
    }),
    method("getAllResponseHeaders", 0, |e, c| {
        let loader = this_loader(e, c)?;
        let Value::Object(headers) = inside(e, loader, X_HEADERS) else {
            return Ok(string(e, ""));
        };
        let mut all = pairs::texts(e, headers)?;
        all.sort();
        let lines: Vec<String> = all
            .iter()
            .map(|(name, value)| format!("{name}: {value}\r\n"))
            .collect();
        Ok(string(e, &lines.concat()))
    }),
    method("overrideMimeType", 1, |e, c| {
        let loader = this_loader(e, c)?;
        let kind = text_argument(e, c, 0)?;
        let kind = string(e, &kind);
        set_inside(e, loader, X_MIME, kind);
        Ok(Value::Undefined)
    }),
];
