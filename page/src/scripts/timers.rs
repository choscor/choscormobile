use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, numbers};

use super::classes::Sort;
use super::{events, run, text_of, world, wrap};
use crate::dom::NodeId;

const MOST: usize = 10_000;
const LEAST_REPEAT: f64 = 4.0;
const DEEP: u32 = 5;

pub struct Timer {
    pub work: Value,
    pub values: Vec<Value>,
    id: u32,
    at: f64,
    every: Option<f64>,
    is_frame: bool,
    depth: u32,
}

pub fn add(engine: &mut Engine, work: Value, values: Vec<Value>, wait: f64, repeats: bool) -> u32 {
    let world = world(engine);
    if world.timers.len() >= MOST {
        return 0;
    }
    world.last_timer += 1;
    let depth = world.timer_depth + 1;
    let least = if depth > DEEP { LEAST_REPEAT } else { 0.0 };
    let wait = if wait.is_finite() { wait } else { 0.0 }.max(least);
    world.timers.push(Timer {
        work,
        values,
        id: world.last_timer,
        at: world.now + wait,
        every: repeats.then_some(wait.max(LEAST_REPEAT)),
        is_frame: false,
        depth,
    });
    world.last_timer
}

pub fn add_from(engine: &mut Engine, call: &Call, repeats: bool) -> Done<Value> {
    let mut work = engine.argument(call, 0);
    if !engine.is_callable(work) {
        let text = text_of(engine, work)?;
        let name = engine.caller_name();
        work = engine.new_function("function", &name, "", &text)?;
    }
    let wait = engine.argument(call, 1);
    let wait = f64::from(numbers::to_i32(engine.to_number(wait)?));
    let values = engine.arguments(call, 2);
    let id = add(engine, work, values, wait, repeats);
    Ok(Value::Number(id.into()))
}

pub fn add_frame(engine: &mut Engine, work: Value) -> u32 {
    let world = world(engine);
    world.last_timer += 1;
    world.timers.push(Timer {
        work,
        values: Vec::new(),
        id: world.last_timer,
        at: world.now,
        every: None,
        is_frame: true,
        depth: 0,
    });
    world.last_timer
}

pub fn remove(engine: &mut Engine, id: f64) {
    let id = numbers::to_u32(id);
    world(engine).timers.retain(|timer| timer.id != id);
}

pub fn later(engine: &mut Engine, id: NodeId, name: &str) {
    if let Value::Object(target) = wrap(engine, id) {
        later_event(engine, target, Sort::Event, name, &[]);
    }
}

pub fn later_event(
    engine: &mut Engine,
    target: ObjectRef,
    sort: Sort,
    name: &str,
    given: &[(&str, Value)],
) {
    let event = events::new(engine, sort, name, (false, false), given);
    world(engine)
        .tasks
        .push_back((target, Value::Object(event)));
}

pub fn has_frames(engine: &mut Engine) -> bool {
    world(engine).timers.iter().any(|timer| timer.is_frame)
}

pub fn next_time(engine: &mut Engine) -> Option<f64> {
    let world = world(engine);
    if !world.tasks.is_empty() {
        return Some(0.0);
    }
    let waits = world
        .timers
        .iter()
        .filter(|timer| !timer.is_frame)
        .map(|timer| timer.at);
    waits.reduce(f64::min)
}

pub fn run_due(engine: &mut Engine) -> Done<()> {
    let waiting = world(engine).tasks.len();
    for _ in 0..waiting {
        let Some((target, event)) = world(engine).tasks.pop_front() else {
            break;
        };
        if let Value::Object(event) = event {
            events::dispatch(engine, target, event)?;
        }
        super::finish_task(engine)?;
    }
    let world = world(engine);
    let (now, last) = (world.now, world.last_timer);
    loop {
        let world = super::world(engine);
        let due = world
            .timers
            .iter()
            .enumerate()
            .filter(|(_, timer)| !timer.is_frame && timer.at <= now && timer.id <= last)
            .min_by(|(_, one), (_, two)| one.at.total_cmp(&two.at).then(one.id.cmp(&two.id)));
        let Some((place, _)) = due else {
            return Ok(());
        };
        let timer = &mut world.timers[place];
        let (work, values, depth) = (timer.work, timer.values.clone(), timer.depth);
        if let Some(every) = timer.every {
            timer.at = now.max(timer.at) + every;
            timer.depth += 1;
        } else {
            world.timers.remove(place);
        }
        world.timer_depth = depth;
        engine.keep(&values);
        let global = Value::Object(engine.global);
        let result = run(engine, work, global, &values);
        super::world(engine).timer_depth = 0;
        result?;
        super::finish_task(engine)?;
    }
}

pub fn run_frames(engine: &mut Engine) -> Done<()> {
    let world = world(engine);
    let time = Value::Number(world.now - world.started);
    let ids: Vec<u32> = world
        .timers
        .iter()
        .filter(|timer| timer.is_frame)
        .map(|timer| timer.id)
        .collect();
    for id in ids {
        let world = super::world(engine);
        let Some(place) = world.timers.iter().position(|timer| timer.id == id) else {
            continue;
        };
        let work = world.timers.remove(place).work;
        run(engine, work, Value::Undefined, &[time])?;
        super::finish_task(engine)?;
    }
    Ok(())
}
