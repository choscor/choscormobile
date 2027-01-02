use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method};

use super::classes::Sort;
use super::{
    fail, held, inside, option, run, set_inside, sort_of, string, text_argument, text_of,
    this_held, timers, world,
};

const IDLE: f64 = 10.0;
const MOST: usize = 2000;
const MOST_WATCHERS: usize = 200;
const NAME: usize = 0;
const KIND: usize = 1;
const START: usize = 2;
const WORK: usize = 0;
const WANTED: usize = 1;
const WAITING: usize = 2;
const IS_ASKED: usize = 3;
const SUPPORTED: [&str; 2] = ["mark", "measure"];

fn now(engine: &mut Engine) -> f64 {
    (engine.clock)(engine) - world(engine).started
}

fn start_of(engine: &Engine, entry: ObjectRef) -> f64 {
    match inside(engine, entry, START) {
        Value::Number(at) => at,
        _ => 0.0,
    }
}

fn is_text(engine: &mut Engine, value: Value, wanted: &str) -> bool {
    text_of(engine, value).is_ok_and(|text| text == wanted)
}

fn copied(engine: &mut Engine, options: Value) -> Done<Value> {
    let detail = option(engine, options, "detail")?;
    if detail.is_nothing() {
        return Ok(Value::Null);
    }
    Ok(super::copies::copy(engine, detail, Value::Undefined)?.0)
}

fn add(engine: &mut Engine, entry: ObjectRef) -> Done<Value> {
    let value = Value::Object(entry);
    engine.keep(&[value]);
    let timings = &mut world(engine).timings;
    if timings.len() >= MOST {
        timings.remove(0);
    }
    timings.push(entry);
    for watcher in world(engine).clocks.clone() {
        tell(engine, watcher, entry)?;
    }
    Ok(value)
}

fn wants(engine: &mut Engine, watcher: ObjectRef, entry: ObjectRef) -> Done<bool> {
    let wanted = inside(engine, watcher, WANTED);
    let kind = inside(engine, entry, KIND);
    let found = engine.invoke(wanted, "includes", &[kind])?;
    Ok(engine.is_true(found))
}

fn tell(engine: &mut Engine, watcher: ObjectRef, entry: ObjectRef) -> Done<()> {
    if !wants(engine, watcher, entry)? {
        return Ok(());
    }
    if let Value::Object(waiting) = inside(engine, watcher, WAITING) {
        engine.append(waiting, Value::Object(entry));
    }
    if inside(engine, watcher, IS_ASKED) != Value::Bool(true) {
        set_inside(engine, watcher, IS_ASKED, Value::Bool(true));
        let work = Value::Object(engine.native(&DELIVER, &[Value::Object(watcher)]));
        timers::add(engine, work, Vec::new(), 0.0, false);
    }
    Ok(())
}

fn taken(engine: &mut Engine, watcher: ObjectRef) -> Value {
    let waiting = inside(engine, watcher, WAITING);
    let fresh = engine.array(Vec::new());
    set_inside(engine, watcher, WAITING, fresh);
    waiting
}

static DELIVER: Native = method("", 0, |e, c| {
    let Value::Object(watcher) = e.data(c, 0) else {
        return Ok(Value::Undefined);
    };
    set_inside(e, watcher, IS_ASKED, Value::Bool(false));
    let waiting = taken(e, watcher);
    if e.list_from(waiting)?.is_empty() {
        return Ok(Value::Undefined);
    }
    let list = held(e, Sort::PerformanceObserverEntryList, Vec::from([waiting]));
    let work = inside(e, watcher, WORK);
    let this = Value::Object(watcher);
    run(e, work, this, &[Value::Object(list), this])?;
    Ok(Value::Undefined)
});

fn entry(
    engine: &mut Engine,
    (sort, kind): (Sort, &str),
    name: &str,
    (start, duration): (f64, f64),
    detail: Value,
) -> ObjectRef {
    engine.keep(&[detail]);
    engine.heap.count(name.len());
    let (name, kind) = (string(engine, name), string(engine, kind));
    let times = [start, duration].map(Value::Number);
    let values = Vec::from([name, kind, times[0], times[1], detail]);
    held(engine, sort, values)
}

fn mark(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    let name = text_argument(engine, call, 0)?;
    let options = engine.argument(call, 1);
    let start = match option(engine, options, "startTime")? {
        Value::Undefined => now(engine),
        value => engine.to_number(value)?,
    };
    if start.is_nan() || start < 0.0 {
        return Err(engine.wrong("A mark can't start before the page"));
    }
    let detail = copied(engine, options)?;
    let sort = (Sort::PerformanceMark, "mark");
    Ok(entry(engine, sort, &name, (start, 0.0), detail))
}

pub fn new_mark(engine: &mut Engine, call: &Call) -> Done<Value> {
    mark(engine, call).map(Value::Object)
}

fn moment(engine: &mut Engine, value: Value) -> Done<f64> {
    if let Value::Number(at) = value {
        return Ok(at);
    }
    let name = text_of(engine, value)?;
    for known in world(engine).timings.clone().into_iter().rev() {
        let (known_name, kind) = (inside(engine, known, NAME), inside(engine, known, KIND));
        if is_text(engine, known_name, &name) && is_text(engine, kind, "mark") {
            return Ok(start_of(engine, known));
        }
    }
    Err(fail(engine, "SyntaxError", "There is no such mark"))
}

fn measure(engine: &mut Engine, call: &Call) -> Done<Value> {
    let name = text_argument(engine, call, 0)?;
    let (first, second) = (engine.argument(call, 1), engine.argument(call, 2));
    let has_options = matches!(first, Value::Object(_));
    let (start, end, duration) = if has_options {
        (
            option(engine, first, "start")?,
            option(engine, first, "end")?,
            option(engine, first, "duration")?,
        )
    } else {
        (first, second, Value::Undefined)
    };
    let duration = match duration {
        Value::Undefined => None,
        value => Some(engine.to_number(value)?),
    };
    let mut known = [None, None];
    for (slot, value) in known.iter_mut().zip([start, end]) {
        if value != Value::Undefined {
            *slot = Some(moment(engine, value)?);
        }
    }
    let now = now(engine);
    let (start, end) = match (known, duration) {
        ([Some(start), Some(end)], None) => (start, end),
        ([Some(start), None], Some(duration)) => (start, start + duration),
        ([None, Some(end)], Some(duration)) => (end - duration, end),
        ([start, end], None) => (start.unwrap_or(0.0), end.unwrap_or(now)),
        _ => return Err(engine.wrong("A measure takes two of start, end and duration")),
    };
    let detail = if has_options {
        copied(engine, first)?
    } else {
        Value::Null
    };
    let sort = (Sort::PerformanceMeasure, "measure");
    let made = entry(engine, sort, &name, (start, end - start), detail);
    add(engine, made)
}

fn clear(engine: &mut Engine, call: &Call, wanted: &str) -> Done<Value> {
    let name = match engine.argument(call, 0) {
        Value::Undefined => None,
        value => Some(text_of(engine, value)?),
    };
    let mut kept = Vec::new();
    for known in world(engine).timings.clone() {
        let (known_name, kind) = (inside(engine, known, NAME), inside(engine, known, KIND));
        let is_named = match &name {
            Some(name) => is_text(engine, known_name, name),
            None => true,
        };
        if !is_named || !is_text(engine, kind, wanted) {
            kept.push(known);
        }
    }
    world(engine).timings = kept;
    Ok(Value::Undefined)
}

fn chosen(
    engine: &mut Engine,
    call: &Call,
    from: Vec<ObjectRef>,
    wanted: [Option<usize>; 2],
) -> Done<Value> {
    let mut limits: Vec<(usize, String)> = Vec::new();
    for (slot, place) in wanted.into_iter().zip([NAME, KIND]) {
        let given = slot.map(|slot| engine.argument(call, slot));
        if let Some(given) = given.filter(|given| *given != Value::Undefined) {
            limits.push((place, text_of(engine, given)?));
        }
    }
    let mut found = Vec::new();
    for known in from {
        let mut fits = true;
        for (place, text) in &limits {
            let value = inside(engine, known, *place);
            fits &= is_text(engine, value, text);
        }
        if fits {
            found.push(known);
        }
    }
    found.sort_by(|one, two| start_of(engine, *one).total_cmp(&start_of(engine, *two)));
    Ok(engine.array(found.into_iter().map(Value::Object).collect()))
}

fn from_page(engine: &mut Engine, call: &Call, wanted: [Option<usize>; 2]) -> Done<Value> {
    let all = world(engine).timings.clone();
    chosen(engine, call, all, wanted)
}

fn from_list(engine: &mut Engine, call: &Call, wanted: [Option<usize>; 2]) -> Done<Value> {
    let list = this_held(engine, call, Sort::PerformanceObserverEntryList)?;
    let all = inside(engine, list, 0);
    let all = engine.list_from(all)?;
    let all = all.into_iter().filter_map(Value::object).collect();
    chosen(engine, call, all, wanted)
}

pub static PERFORMANCE: &[Native] = &[
    method("now", 0, |e, _| Ok(Value::Number(now(e)))),
    method("get timeOrigin", 0, |e, _| {
        Ok(Value::Number(world(e).started))
    }),
    method("toJSON", 0, |e, _| {
        let made = e.new_object();
        let started = Value::Number(world(e).started);
        e.put(made, "timeOrigin", started)?;
        Ok(Value::Object(made))
    }),
    method("mark", 1, |e, c| {
        let made = mark(e, c)?;
        add(e, made)
    }),
    method("measure", 1, measure),
    method("clearMarks", 0, |e, c| clear(e, c, "mark")),
    method("clearMeasures", 0, |e, c| clear(e, c, "measure")),
    method("clearResourceTimings", 0, |_, _| Ok(Value::Undefined)),
    method("setResourceTimingBufferSize", 1, |_, _| {
        Ok(Value::Undefined)
    }),
    method("getEntries", 0, |e, c| from_page(e, c, [None, None])),
    method("getEntriesByType", 1, |e, c| {
        from_page(e, c, [None, Some(0)])
    }),
    method("getEntriesByName", 1, |e, c| {
        from_page(e, c, [Some(0), Some(1)])
    }),
];

pub static LIST: &[Native] = &[
    method("getEntries", 0, |e, c| from_list(e, c, [None, None])),
    method("getEntriesByType", 1, |e, c| {
        from_list(e, c, [None, Some(0)])
    }),
    method("getEntriesByName", 1, |e, c| {
        from_list(e, c, [Some(0), Some(1)])
    }),
];

pub static ENTRY: &[Native] = &[method("toJSON", 0, |e, c| {
    let sort = c.this.object().and_then(|entry| sort_of(e, entry));
    let (Value::Object(entry), Some(sort)) = (c.this, sort) else {
        return Err(e.wrong("Illegal invocation"));
    };
    let made = e.new_object();
    for (place, (name, _)) in super::fields::all(sort).into_iter().enumerate() {
        let value = inside(e, entry, place);
        e.put(made, name, value)?;
    }
    Ok(Value::Object(made))
})];

pub static KINDS: &[Native] = &[method("get supportedEntryTypes", 0, |e, _| {
    let names = SUPPORTED.iter().map(|name| string(e, name)).collect();
    Ok(e.array(names))
})];

pub fn construct(engine: &mut Engine, call: &Call) -> Done<Value> {
    let work = engine.argument(call, 0);
    let work = engine.callable(work)?;
    let (wanted, waiting) = (engine.array(Vec::new()), engine.array(Vec::new()));
    let values = Vec::from([work, wanted, waiting, Value::Bool(false)]);
    let made = held(engine, Sort::PerformanceObserver, values);
    Ok(Value::Object(made))
}

pub static OBSERVER: &[Native] = &[
    method("observe", 0, |e, c| {
        let watcher = this_held(e, c, Sort::PerformanceObserver)?;
        let options = e.argument(c, 0);
        let many = option(e, options, "entryTypes")?;
        let one = option(e, options, "type")?;
        let names = match (many, one) {
            (Value::Undefined, Value::Undefined) => {
                return Err(e.wrong("The options need entryTypes or a type"));
            }
            (Value::Undefined, one) => Vec::from([one]),
            (many, _) => e.list_from(many)?,
        };
        let mut wanted = Vec::new();
        for name in names {
            let name = text_of(e, name)?;
            if SUPPORTED.contains(&name.as_str()) {
                wanted.push(string(e, &name));
            }
        }
        if wanted.is_empty() {
            return Ok(Value::Undefined);
        }
        if many == Value::Undefined {
            let known = inside(e, watcher, WANTED);
            wanted.extend(e.list_from(known)?);
        }
        let wanted = e.array(wanted);
        set_inside(e, watcher, WANTED, wanted);
        let clocks = &mut world(e).clocks;
        if !clocks.contains(&watcher) && clocks.len() < MOST_WATCHERS {
            clocks.push(watcher);
        }
        let is_late = option(e, options, "buffered")?;
        if many == Value::Undefined && e.is_true(is_late) {
            for entry in world(e).timings.clone() {
                let kind = inside(e, entry, KIND);
                let wanted = text_of(e, one)?;
                if is_text(e, kind, &wanted) {
                    tell(e, watcher, entry)?;
                }
            }
        }
        Ok(Value::Undefined)
    }),
    method("disconnect", 0, |e, c| {
        let watcher = this_held(e, c, Sort::PerformanceObserver)?;
        world(e).clocks.retain(|known| *known != watcher);
        taken(e, watcher);
        let none = e.array(Vec::new());
        set_inside(e, watcher, WANTED, none);
        Ok(Value::Undefined)
    }),
    method("takeRecords", 0, |e, c| {
        let watcher = this_held(e, c, Sort::PerformanceObserver)?;
        Ok(taken(e, watcher))
    }),
];

pub static DEADLINE: &[Native] = &[method("timeRemaining", 0, |e, c| {
    let deadline = this_held(e, c, Sort::IdleDeadline)?;
    let now = (e.clock)(e);
    let ends = if let Value::Number(ends) = inside(e, deadline, 1) {
        ends
    } else {
        set_inside(e, deadline, 1, Value::Number(now + IDLE));
        now + IDLE
    };
    let left = ends - now;
    Ok(Value::Number(left.clamp(0.0, IDLE)))
})];

static TASK: Native = method("", 0, |e, c| {
    let (work, promise, signal) = (e.data(c, 0), e.data(c, 1), e.data(c, 2));
    let Value::Object(promise) = promise else {
        return Ok(Value::Undefined);
    };
    if let Some(reason) = stopped(e, signal) {
        e.reject(promise, reason);
        return Ok(Value::Undefined);
    }
    if work == Value::Undefined {
        e.resolve(promise, Value::Undefined)?;
        return Ok(Value::Undefined);
    }
    match e.call(work, Value::Undefined, &[]) {
        Ok(value) => e.resolve(promise, value)?,
        Err(Thrown::Value(reason)) => e.reject(promise, reason),
        Err(other) => return Err(other),
    }
    Ok(Value::Undefined)
});

fn stopped(engine: &Engine, signal: Value) -> Option<Value> {
    let signal = signal.object()?;
    let is_signal = sort_of(engine, signal) == Some(Sort::AbortSignal);
    let is_stopped = is_signal && inside(engine, signal, 0) == Value::Bool(true);
    is_stopped.then(|| inside(engine, signal, 1))
}

fn plan(engine: &mut Engine, work: Value, signal: Value, wait: f64) -> Value {
    let promise = Value::Object(engine.new_promise());
    engine.keep(&[promise]);
    let task = engine.native(&TASK, &[work, promise, signal]);
    timers::add(engine, Value::Object(task), Vec::new(), wait, false);
    promise
}

pub static SCHEDULER: &[Native] = &[
    method("postTask", 1, |e, c| {
        let work = e.argument(c, 0);
        let work = e.callable(work)?;
        let options = e.argument(c, 1);
        let signal = option(e, options, "signal")?;
        let wait = match option(e, options, "delay")? {
            Value::Undefined => 0.0,
            value => e.to_number(value)?.max(0.0),
        };
        Ok(plan(e, work, signal, wait))
    }),
    method("yield", 0, |e, _| {
        Ok(plan(e, Value::Undefined, Value::Undefined, 0.0))
    }),
];
