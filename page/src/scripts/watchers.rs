use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method};

use super::classes::Sort;
use super::{
    held, inside, node_argument, number, option, page, places, run, string, text_of, this_held,
    world, wrap, wrapped,
};
use crate::dom::NodeId;
use crate::layout::Point;

const WORK: usize = 0;
const ROOT: usize = 1;
const MARGIN: usize = 2;
const THRESHOLDS: usize = 3;
const FIRST: usize = 4;
const MOST_ROUNDS: usize = 4;

type Area = (Point, Point);

pub struct Sight {
    pub watcher: ObjectRef,
    pub node: NodeId,
    is_size: bool,
    size: Option<Point>,
    step: Option<usize>,
}

struct Seen {
    area: Area,
    shared: Area,
    root: Area,
    ratio: f32,
    is_shared: bool,
}

pub fn construct(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let work = engine.argument(call, 0);
    let work = engine.callable(work)?;
    let options = engine.argument(call, 1);
    let mut values = Vec::from([work]);
    if sort == Sort::IntersectionObserver {
        let root = option(engine, options, "root")?;
        let is_node = wrapped(engine, root).is_some_and(|id| {
            let document = &page(engine).document;
            document.element(id).is_some()
        });
        values.push(if is_node { root } else { Value::Null });
        let margin = match option(engine, options, "rootMargin")? {
            Value::Undefined => String::from("0px 0px 0px 0px"),
            margin => text_of(engine, margin)?,
        };
        let Some(margin) = tidy_margin(&margin) else {
            return Err(super::fail(
                engine,
                "SyntaxError",
                "rootMargin must be in pixels or percent",
            ));
        };
        values.push(string(engine, &margin));
        let given = option(engine, options, "threshold")?;
        let list = match given {
            Value::Undefined => Vec::from([Value::Number(0.0)]),
            Value::Object(_) => engine.list_from(given)?,
            one => Vec::from([one]),
        };
        let mut thresholds = Vec::new();
        for value in list {
            let value = engine.to_number(value)?;
            if !(0.0..=1.0).contains(&value) {
                return Err(engine.out_of_range("A threshold must be between 0 and 1"));
            }
            thresholds.push(value);
        }
        thresholds.sort_by(f64::total_cmp);
        let thresholds = thresholds.into_iter().map(Value::Number).collect();
        values.push(engine.array(thresholds));
    } else {
        values.extend([Value::Null, Value::Null, Value::Null]);
    }
    Ok(Value::Object(held(engine, sort, values)))
}

fn tidy_margin(text: &str) -> Option<String> {
    let sides: Option<Vec<&str>> = text
        .split_whitespace()
        .map(|side| {
            let (amount, unit) = match side.strip_suffix("px") {
                Some(amount) => (amount, "px"),
                None => (side.strip_suffix('%').unwrap_or(side), "%"),
            };
            let is_right = amount.parse::<f32>().is_ok();
            (is_right && (side.ends_with(unit) || amount == "0")).then_some(side)
        })
        .collect();
    let sides = sides?;
    let side = |place: usize| sides.get(place).copied();
    let top = side(0).unwrap_or("0px");
    let right = side(1).unwrap_or(top);
    let bottom = side(2).unwrap_or(top);
    let left = side(3).unwrap_or(right);
    (sides.len() <= 4).then(|| format!("{top} {right} {bottom} {left}"))
}

fn this(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, bool)> {
    if let Value::Object(object) = call.this
        && super::sort_of(engine, object) == Some(Sort::ResizeObserver)
    {
        return Ok((object, true));
    }
    Ok((this_held(engine, call, Sort::IntersectionObserver)?, false))
}

fn take(engine: &mut Engine, watcher: ObjectRef) -> Vec<Value> {
    let values = engine.heap.object_mut(watcher).held_mut();
    let records = values.map_or_else(Vec::new, |values| values.split_off(FIRST));
    engine.keep(&records);
    records
}

pub static WATCHER: &[Native] = &[
    method("observe", 1, |e, c| {
        let (watcher, is_size) = this(e, c)?;
        let node = node_argument(e, c, 0)?;
        let sights = &mut world(e).sights;
        let is_known = sights
            .iter()
            .any(|sight| sight.watcher == watcher && sight.node == node);
        if !is_known {
            sights.push(Sight {
                watcher,
                node,
                is_size,
                size: None,
                step: None,
            });
            world(e).watched = None;
        }
        Ok(Value::Undefined)
    }),
    method("unobserve", 1, |e, c| {
        let (watcher, _) = this(e, c)?;
        let node = node_argument(e, c, 0)?;
        world(e)
            .sights
            .retain(|sight| sight.watcher != watcher || sight.node != node);
        Ok(Value::Undefined)
    }),
    method("disconnect", 0, |e, c| {
        let (watcher, _) = this(e, c)?;
        world(e).sights.retain(|sight| sight.watcher != watcher);
        take(e, watcher);
        Ok(Value::Undefined)
    }),
];

pub static SIGHTS: &[Native] = &[
    method("takeRecords", 0, |e, c| {
        let (watcher, _) = this(e, c)?;
        let records = take(e, watcher);
        Ok(e.array(records))
    }),
    method("get root", 0, |e, c| {
        let (watcher, _) = this(e, c)?;
        Ok(inside(e, watcher, ROOT))
    }),
    method("get rootMargin", 0, |e, c| {
        let (watcher, _) = this(e, c)?;
        Ok(inside(e, watcher, MARGIN))
    }),
    method("get thresholds", 0, |e, c| {
        let (watcher, _) = this(e, c)?;
        Ok(inside(e, watcher, THRESHOLDS))
    }),
];

fn grown((at, size): Area, margin: &str) -> Area {
    let amounts: Vec<f32> = margin
        .split(' ')
        .zip([size.1, size.0, size.1, size.0])
        .map(|(side, whole)| match side.strip_suffix('%') {
            Some(share) => share.parse::<f32>().unwrap_or(0.0) * whole / 100.0,
            None => side.trim_end_matches("px").parse().unwrap_or(0.0),
        })
        .collect();
    let &[top, right, bottom, left] = amounts.as_slice() else {
        return (at, size);
    };
    (
        (at.0 - left, at.1 - top),
        (size.0 + left + right, size.1 + top + bottom),
    )
}

fn shared(one: Area, two: Area) -> Option<Area> {
    let from = (one.0.0.max(two.0.0), one.0.1.max(two.0.1));
    let to = (
        (one.0.0 + one.1.0).min(two.0.0 + two.1.0),
        (one.0.1 + one.1.1).min(two.0.1 + two.1.1),
    );
    (from.0 <= to.0 && from.1 <= to.1).then_some((from, (to.0 - from.0, to.1 - from.1)))
}

fn look(engine: &mut Engine, watcher: ObjectRef, node: NodeId) -> Done<Seen> {
    let root = inside(engine, watcher, ROOT);
    let root = wrapped(engine, root);
    let view = ((0.0, 0.0), page(engine).view());
    let margin = inside(engine, watcher, MARGIN);
    let margin = text_of(engine, margin)?;
    let root_area = match root {
        Some(root) => places::view_rect(engine, root).unwrap_or_default(),
        None => view,
    };
    let root_area = grown(root_area, &margin);
    let found = places::view_rect(engine, node);
    let mut visible = found.and_then(|area| shared(area, root_area));
    for holder in places::holders(engine, node) {
        if Some(holder) == root {
            break;
        }
        let clip = places::view_rect(engine, holder);
        visible = visible.and_then(|area| shared(area, clip?));
    }
    let area = found.unwrap_or_default();
    let whole = area.1.0 * area.1.1;
    let part = visible.map_or(0.0, |(_, size)| size.0 * size.1);
    let ratio = match visible {
        Some(_) if whole > 0.0 => part / whole,
        Some(_) => 1.0,
        None => 0.0,
    };
    Ok(Seen {
        area,
        shared: visible.unwrap_or_default(),
        root: root_area,
        ratio,
        is_shared: visible.is_some(),
    })
}

fn note_sight(engine: &mut Engine, place: usize, watcher: ObjectRef, node: NodeId) -> Done<bool> {
    let seen = look(engine, watcher, node)?;
    let thresholds = inside(engine, watcher, THRESHOLDS);
    let mut step = 0;
    if seen.is_shared {
        step = 1;
        for threshold in engine.list_from(thresholds)? {
            if matches!(threshold, Value::Number(least) if f64::from(seen.ratio) >= least) {
                step += 1;
            }
        }
    }
    let sight = &mut world(engine).sights[place];
    if sight.step == Some(step) {
        return Ok(false);
    }
    sight.step = Some(step);
    let now = world(engine).now - world(engine).started;
    let values = Vec::from([
        places::rect(engine, seen.area),
        places::rect(engine, seen.shared),
        places::rect(engine, seen.root),
        number(seen.ratio),
        Value::Bool(seen.is_shared),
        wrap(engine, node),
        Value::Number(now),
    ]);
    add(engine, watcher, Sort::IntersectionObserverEntry, values);
    Ok(true)
}

fn add(engine: &mut Engine, watcher: ObjectRef, sort: Sort, values: Vec<Value>) {
    let entry = Value::Object(held(engine, sort, values));
    if let Some(values) = engine.heap.object_mut(watcher).held_mut() {
        values.push(entry);
    }
}

fn note_size(engine: &mut Engine, place: usize, watcher: ObjectRef, node: NodeId) -> bool {
    let (at, size) = places::inner_size(engine, node).unwrap_or_default();
    let sight = &mut world(engine).sights[place];
    if sight.size == Some(size) || sight.size.is_none() && size == (0.0, 0.0) {
        sight.size = Some(size);
        return false;
    }
    sight.size = Some(size);
    let density = page(engine).around().density;
    let outer = places::view_rect(engine, node).map_or(size, |(_, size)| size);
    let content = one_size(engine, size);
    let border = one_size(engine, outer);
    let device = one_size(engine, (size.0 * density, size.1 * density));
    let values = Vec::from([
        wrap(engine, node),
        places::rect(engine, (at, size)),
        border,
        content,
        device,
    ]);
    add(engine, watcher, Sort::ResizeObserverEntry, values);
    true
}

fn one_size(engine: &mut Engine, size: Point) -> Value {
    let values = Vec::from([number(size.0), number(size.1)]);
    let made = Value::Object(held(engine, Sort::ResizeObserverSize, values));
    engine.array(Vec::from([made]))
}

pub fn is_waiting(engine: &mut Engine) -> bool {
    if world(engine).sights.is_empty() {
        return false;
    }
    let now = state(engine);
    world(engine).watched != Some(now)
}

fn state(engine: &mut Engine) -> (u64, u64, u64) {
    let world = world(engine);
    let moved = world.scrolls.values().chain([&world.scroll]);
    let moved = moved.fold(0_u64, |sum, at| {
        sum.wrapping_mul(31)
            .wrapping_add(u64::from(at.0.to_bits()) << 32 | u64::from(at.1.to_bits()))
    });
    let view = world.page.view();
    let view = u64::from(view.0.to_bits()) << 32 | u64::from(view.1.to_bits());
    let (changes, choices) = (world.page.document.changes(), world.page.choices());
    (changes, choices, moved ^ view)
}

pub fn watch(engine: &mut Engine) -> Done<()> {
    for _ in 0..MOST_ROUNDS {
        if !is_waiting(engine) {
            return Ok(());
        }
        let now = state(engine);
        world(engine).watched = Some(now);
        let mut told: Vec<ObjectRef> = Vec::new();
        let sights: Vec<(ObjectRef, NodeId, bool)> = world(engine)
            .sights
            .iter()
            .map(|sight| (sight.watcher, sight.node, sight.is_size))
            .collect();
        for (place, (watcher, node, is_size)) in sights.into_iter().enumerate() {
            let has_news = if is_size {
                note_size(engine, place, watcher, node)
            } else {
                note_sight(engine, place, watcher, node)?
            };
            if has_news && !told.contains(&watcher) {
                engine.keep(&[Value::Object(watcher)]);
                told.push(watcher);
            }
        }
        for watcher in told {
            let records = take(engine, watcher);
            if records.is_empty() {
                continue;
            }
            let list = engine.array(records);
            let work = inside(engine, watcher, WORK);
            let this = Value::Object(watcher);
            run(engine, work, this, &[list, this])?;
        }
        super::finish_task(engine)?;
    }
    Ok(())
}
