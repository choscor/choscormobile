use super::{class, method};
use crate::atoms::Atom;
use crate::heap::{ObjectRef, Value};
use crate::letters::{Builder, Letters};
use crate::names;
use crate::numbers;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Known, Native, Stop, Thrown};
use crate::shape::Flags;
use alloc::vec::Vec;

const LARGEST: f64 = 9_007_199_254_740_991.0;
const MOST_ITEMS: f64 = 100_000_000.0;

pub type Subject = (ObjectRef, f64);

static ARRAY: Native = class("Array", 1, |engine, call| {
    let class = call.new_target.unwrap_or(call.function);
    let prototype = engine.prototype_of(class, Known::Array)?;
    let values = engine.arguments(call, 0);
    if let [Value::Number(length)] = values[..] {
        let Value::Object(array) = engine.array(Vec::new()) else {
            return Ok(Value::Undefined);
        };
        engine.set_prototype(array, Some(prototype))?;
        engine.set(Value::Object(array), names::LENGTH, Value::Number(length))?;
        return Ok(Value::Object(array));
    }
    let array = engine.array(values);
    if let Value::Object(array) = array {
        engine.set_prototype(array, Some(prototype))?;
    }
    Ok(array)
});

static STATICS: &[Native] = &[
    method("from", 1, |engine, call| {
        let (values, work) = (engine.argument(call, 0), engine.argument(call, 1));
        let this = engine.argument(call, 2);
        if work != Value::Undefined {
            engine.callable(work)?;
        }
        let method = engine.method_of(values, names::ITERATOR)?;
        let is_class = engine.is_constructor(call.this);
        let Some(method) = method else {
            let source = engine.to_object(values)?;
            let length = engine.length_of(source)?;
            let result = if is_class {
                engine.make(call.this, &[Value::Number(length)])?
            } else {
                engine.sized_array(length)?
            };
            let result = engine.object_argument(result)?;
            let mut place = 0.0;
            while place < length {
                let mut value = engine.at(source, place)?;
                if work != Value::Undefined {
                    value = engine.call(work, this, &[value, Value::Number(place)])?;
                }
                engine.define_at(result, place, value)?;
                place += 1.0;
                engine.count_step()?;
            }
            engine.set(Value::Object(result), names::LENGTH, Value::Number(length))?;
            return Ok(Value::Object(result));
        };
        let result = if is_class {
            engine.make(call.this, &[])?
        } else {
            engine.array(Vec::new())
        };
        let result = engine.object_argument(result)?;
        let mut place = 0.0;
        let (iterator, next) = engine.iterator_by(values, method)?;
        engine.each_of(iterator, next, &mut |engine, mut value| {
            if work != Value::Undefined {
                value = engine.call(work, this, &[value, Value::Number(place)])?;
            }
            engine.define_at(result, place, value)?;
            place += 1.0;
            Ok(true)
        })?;
        engine.set(Value::Object(result), names::LENGTH, Value::Number(place))?;
        Ok(Value::Object(result))
    }),
    method("fromAsync", 1, |engine, call| {
        let work = engine.new_function(
            "async function",
            "anonymous",
            "values, work, self",
            FROM_ASYNC,
        )?;
        let values = engine.arguments(call, 0);
        engine.call(work, call.this, &values)
    }),
    method("isArray", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.is_array(value).map(Value::Bool)
    }),
    method("of", 0, |engine, call| {
        let values = engine.arguments(call, 0);
        let length = Value::Number(numbers::from_usize(values.len()));
        if !engine.is_constructor(call.this) {
            return Ok(engine.array(values));
        }
        let result = engine.make(call.this, &[length])?;
        let object = engine.object_argument(result)?;
        for (place, value) in values.into_iter().enumerate() {
            engine.define_at(object, numbers::from_usize(place), value)?;
        }
        engine.set(result, names::LENGTH, length)?;
        Ok(result)
    }),
];

const FROM_ASYNC: &str = "'use strict';
if (work !== undefined && typeof work !== 'function') throw new TypeError(work + ' is not a function');
const make = typeof this === 'function' && this.prototype !== undefined ? this : Array;
const put = (to, at, value) => Object.defineProperty(to, at, { value, writable: true, enumerable: true, configurable: true });
let at = 0;
const later = values[Symbol.asyncIterator];
const sooner = later == null ? values[Symbol.iterator] : later;
if (sooner != null) {
  const all = new make();
  const source = { [later == null ? Symbol.iterator : Symbol.asyncIterator]: () => Reflect.apply(sooner, values, []) };
  for await (let value of source) { if (work) value = await work.call(self, value, at); put(all, at++, value); }
  all.length = at;
  return all;
}
const from = Object(values);
const length = Math.min(Math.max(Math.trunc(from.length) || 0, 0), 2 ** 53 - 1);
const all = new make(length);
for (; at < length; at++) { let value = await from[at]; if (work) value = await work.call(self, value, at); put(all, at, value); }
all.length = length;
return all;";

pub fn on(
    engine: &mut Engine,
    call: &Call,
    subject: fn(&mut Engine, &Call) -> Done<Subject>,
    work: fn(&mut Engine, Subject, &Call) -> Done<Value>,
) -> Done<Value> {
    let subject = subject(engine, call)?;
    work(engine, subject, call)
}

macro_rules! shared {
    ($subject:path, $holder:path) => {{
        use $crate::library::array::{self, on};
        use $crate::library::method;
        use $crate::object::Walked;
        &[
            method("at", 1, |e, c| on(e, c, $subject, array::item_at)),
            method("every", 1, |e, c| on(e, c, $subject, array::every)),
            method("some", 1, |e, c| on(e, c, $subject, array::some)),
            method("forEach", 1, |e, c| on(e, c, $subject, array::for_each)),
            method("find", 1, |e, c| {
                on(e, c, $subject, |e, s, c| e.search_list(s, c, true, false))
            }),
            method("findIndex", 1, |e, c| {
                on(e, c, $subject, |e, s, c| e.search_list(s, c, true, true))
            }),
            method("findLast", 1, |e, c| {
                on(e, c, $subject, |e, s, c| e.search_list(s, c, false, false))
            }),
            method("findLastIndex", 1, |e, c| {
                on(e, c, $subject, |e, s, c| e.search_list(s, c, false, true))
            }),
            method("includes", 1, |e, c| on(e, c, $subject, array::includes)),
            method("indexOf", 1, |e, c| on(e, c, $subject, array::index_of)),
            method("lastIndexOf", 1, |e, c| {
                on(e, c, $subject, array::last_index_of)
            }),
            method("join", 1, |e, c| on(e, c, $subject, array::join)),
            method("toLocaleString", 0, |e, c| {
                on(e, c, $subject, |e, s, c| {
                    let words = [e.argument(c, 0), e.argument(c, 1)];
                    e.join_list(s, Err(words))
                })
            }),
            method("reduce", 1, |e, c| {
                on(e, c, $subject, |e, s, c| e.reduce_list(s, c, false))
            }),
            method("reduceRight", 1, |e, c| {
                on(e, c, $subject, |e, s, c| e.reduce_list(s, c, true))
            }),
            method("reverse", 0, |e, c| on(e, c, $subject, array::reverse)),
            method("copyWithin", 2, |e, c| {
                on(e, c, $subject, array::copy_within)
            }),
            method("entries", 0, |e, c| {
                on(e, c, $holder, |e, s, _| {
                    Ok(e.object_iterator(s.0, Walked::Entries))
                })
            }),
            method("keys", 0, |e, c| {
                on(e, c, $holder, |e, s, _| {
                    Ok(e.object_iterator(s.0, Walked::Keys))
                })
            }),
            method("values", 0, |e, c| {
                on(e, c, $holder, |e, s, _| {
                    Ok(e.object_iterator(s.0, Walked::Values))
                })
            }),
        ]
    }};
}

pub(super) use shared;

static SHARED: &[Native] = shared!(Engine::list_subject, Engine::list_holder);

static METHODS: &[Native] = &[
    method("concat", 1, |engine, call| {
        let own = engine.to_object(call.this)?;
        let result = engine.list_like(own, 0.0)?;
        let mut place = 0.0;
        let mut all = engine.arguments(call, 0);
        all.insert(0, Value::Object(own));
        for value in all {
            let Some(source) = engine.spreadable(value)? else {
                engine.define_at(result, place, value)?;
                place += 1.0;
                continue;
            };
            let length = engine.length_of(source)?;
            if place + length > LARGEST {
                return Err(engine.wrong("The array is too long"));
            }
            engine.copy_items(source, 0.0, length, result, place)?;
            place += length;
        }
        engine.set(Value::Object(result), names::LENGTH, Value::Number(place))?;
        Ok(Value::Object(result))
    }),
    method("fill", 1, |engine, call| {
        let (object, length) = engine.list_subject(call)?;
        let value = engine.argument(call, 0);
        let (start, end) = (engine.argument(call, 1), engine.argument(call, 2));
        let mut place = engine.place_in(start, length, 0.0)?;
        let end = engine.place_in(end, length, length)?;
        while place < end {
            engine.set_at(object, place, value)?;
            place += 1.0;
            engine.count_step()?;
        }
        Ok(Value::Object(object))
    }),
    method("filter", 1, |engine, call| {
        let subject = engine.list_subject(call)?;
        let work = engine.argument(call, 0);
        engine.callable(work)?;
        let result = engine.list_like(subject.0, 0.0)?;
        let mut count = 0.0;
        engine.each_item(subject, call, |engine, value, answer, _| {
            if engine.is_true(answer) {
                engine.define_at(result, count, value)?;
                count += 1.0;
            }
            Ok(None)
        })?;
        Ok(Value::Object(result))
    }),
    method("map", 1, |engine, call| {
        let subject = engine.list_subject(call)?;
        let work = engine.argument(call, 0);
        engine.callable(work)?;
        let result = engine.list_like(subject.0, subject.1)?;
        engine.each_item(subject, call, |engine, _, answer, place| {
            engine.define_at(result, place, answer)?;
            Ok(None)
        })?;
        Ok(Value::Object(result))
    }),
    method("flat", 0, |engine, call| {
        let (object, length) = engine.list_subject(call)?;
        let depth = match engine.argument(call, 0) {
            Value::Undefined => 1.0,
            depth => engine.to_whole(depth)?,
        };
        let result = engine.list_like(object, 0.0)?;
        engine.flatten((object, length), depth, result, &mut 0.0)?;
        Ok(Value::Object(result))
    }),
    method("flatMap", 1, |engine, call| {
        let subject = engine.list_subject(call)?;
        let work = engine.argument(call, 0);
        engine.callable(work)?;
        let result = engine.list_like(subject.0, 0.0)?;
        let mut count = 0.0;
        engine.each_item(subject, call, |engine, _, answer, _| {
            if engine.is_array(answer)?
                && let Value::Object(inner) = answer
            {
                let length = engine.length_of(inner)?;
                engine.flatten((inner, length), 0.0, result, &mut count)?;
            } else {
                engine.define_at(result, count, answer)?;
                count += 1.0;
            }
            Ok(None)
        })?;
        Ok(Value::Object(result))
    }),
    method("pop", 0, |engine, call| {
        if let Some(array) = engine.dense(call.this) {
            let here = engine.heap.object_mut(array);
            let value = here.elements.pop();
            here.length = here.length.saturating_sub(1);
            return Ok(value.unwrap_or_default());
        }
        let (object, length) = engine.list_subject(call)?;
        let last = (length - 1.0).max(0.0);
        let mut value = Value::Undefined;
        if length > 0.0 {
            value = engine.at(object, last)?;
            engine.delete_at(object, last)?;
        }
        engine.set(Value::Object(object), names::LENGTH, Value::Number(last))?;
        Ok(value)
    }),
    method("push", 1, |engine, call| {
        if let Some(array) = engine.dense(call.this) {
            for place in 0..call.count {
                engine.append(array, engine.argument(call, place));
            }
            let length = engine.heap.object(array).length;
            return Ok(Value::Number(length.into()));
        }
        let (object, mut length) = engine.list_subject(call)?;
        if length + numbers::from_usize(call.count) > LARGEST {
            return Err(engine.wrong("The array is too long"));
        }
        for value in engine.arguments(call, 0) {
            engine.set_at(object, length, value)?;
            length += 1.0;
        }
        let length = Value::Number(length);
        engine.set(Value::Object(object), names::LENGTH, length)?;
        Ok(length)
    }),
    method("shift", 0, |engine, call| {
        if let Some(array) = engine.dense(call.this) {
            let here = engine.heap.object_mut(array);
            if here.elements.is_empty() {
                return Ok(Value::Undefined);
            }
            here.length -= 1;
            return Ok(here.elements.remove(0));
        }
        let (object, length) = engine.list_subject(call)?;
        let mut value = Value::Undefined;
        if length > 0.0 {
            value = engine.at(object, 0.0)?;
            engine.move_items(object, 1.0, 0.0, length - 1.0)?;
            engine.delete_at(object, length - 1.0)?;
        }
        let left = Value::Number((length - 1.0).max(0.0));
        engine.set(Value::Object(object), names::LENGTH, left)?;
        Ok(value)
    }),
    method("unshift", 1, |engine, call| {
        let values = engine.arguments(call, 0);
        let count = numbers::from_usize(values.len());
        if let Some(array) = engine.dense(call.this) {
            let here = engine.heap.object_mut(array);
            here.elements.splice(0..0, values);
            here.length = u32::try_from(here.elements.len()).unwrap_or(u32::MAX);
            let length = here.length;
            engine.heap.count(call.count * size_of::<Value>());
            return Ok(Value::Number(length.into()));
        }
        let (object, length) = engine.list_subject(call)?;
        if count > 0.0 {
            if length + count > LARGEST {
                return Err(engine.wrong("The array is too long"));
            }
            engine.move_items(object, 0.0, count, length)?;
            for (place, value) in values.into_iter().enumerate() {
                engine.set_at(object, numbers::from_usize(place), value)?;
            }
        }
        let length = Value::Number(length + count);
        engine.set(Value::Object(object), names::LENGTH, length)?;
        Ok(length)
    }),
    method("slice", 2, |engine, call| {
        let (object, length) = engine.list_subject(call)?;
        let (start, end) = (engine.argument(call, 0), engine.argument(call, 1));
        let start = engine.place_in(start, length, 0.0)?;
        let end = engine.place_in(end, length, length)?;
        let count = (end - start).max(0.0);
        let result = engine.list_like(object, count)?;
        engine.copy_items(object, start, count, result, 0.0)?;
        engine.set(Value::Object(result), names::LENGTH, Value::Number(count))?;
        Ok(Value::Object(result))
    }),
    method("sort", 1, |engine, call| {
        let compare = engine.comparer(call)?;
        let (object, length) = engine.list_subject(call)?;
        let mut values = Vec::new();
        let mut place = 0.0;
        while place < length {
            if let Some(value) = engine.find_at(object, place)? {
                values.push(value);
                engine.room_to_hold(&values)?;
            }
            place += 1.0;
            engine.count_step()?;
        }
        let values = engine.sorted(values, compare)?;
        let count = numbers::from_usize(values.len());
        for (place, value) in values.into_iter().enumerate() {
            engine.set_at(object, numbers::from_usize(place), value)?;
        }
        let mut place = count;
        while place < length {
            if engine.find_at(object, place)?.is_some() {
                engine.delete_at(object, place)?;
            }
            place += 1.0;
            engine.count_step()?;
        }
        Ok(Value::Object(object))
    }),
    method("splice", 2, |engine, call| {
        let (object, length) = engine.list_subject(call)?;
        let (start, skipped) = engine.splice_range(call, length)?;
        let values = engine.arguments(call, 2);
        let count = numbers::from_usize(values.len());
        if length + count - skipped > LARGEST {
            return Err(engine.wrong("The array is too long"));
        }
        let removed = engine.list_like(object, skipped)?;
        engine.copy_items(object, start, skipped, removed, 0.0)?;
        engine.set(
            Value::Object(removed),
            names::LENGTH,
            Value::Number(skipped),
        )?;
        let after = length - skipped + count;
        if let Some(array) = engine.dense(Value::Object(object)) {
            let (from, size) = (numbers::to_usize(start), numbers::to_usize(skipped));
            let here = engine.heap.object_mut(array);
            if from + size <= here.elements.len() {
                here.elements.splice(from..from + size, values);
                here.length = u32::try_from(here.elements.len()).unwrap_or(u32::MAX);
                engine.heap.count(call.count * size_of::<Value>());
                return Ok(Value::Object(removed));
            }
        }
        if count.to_bits() != skipped.to_bits() {
            let rest = length - start - skipped;
            engine.move_items(object, start + skipped, start + count, rest)?;
        }
        let mut place = length;
        while place > after {
            place -= 1.0;
            engine.delete_at(object, place)?;
            engine.count_step()?;
        }
        for (place, value) in values.into_iter().enumerate() {
            engine.set_at(object, start + numbers::from_usize(place), value)?;
        }
        engine.set(Value::Object(object), names::LENGTH, Value::Number(after))?;
        Ok(Value::Object(removed))
    }),
    method("toReversed", 0, |engine, call| {
        let subject = engine.list_subject(call)?;
        let mut values = engine.all_items(subject)?;
        values.reverse();
        Ok(engine.array(values))
    }),
    method("toSorted", 1, |engine, call| {
        let compare = engine.comparer(call)?;
        let subject = engine.list_subject(call)?;
        let values = engine.all_items(subject)?;
        let values = engine.sorted(values, compare)?;
        Ok(engine.array(values))
    }),
    method("toSpliced", 2, |engine, call| {
        let subject = engine.list_subject(call)?;
        let (start, skipped) = engine.splice_range(call, subject.1)?;
        let added = engine.arguments(call, 2);
        if subject.1 - skipped + numbers::from_usize(added.len()) > LARGEST {
            return Err(engine.wrong("The array is too long"));
        }
        let mut values = engine.all_items(subject)?;
        let start = numbers::to_usize(start);
        values.splice(start..start + numbers::to_usize(skipped), added);
        Ok(engine.array(values))
    }),
    method("toString", 0, |engine, call| {
        let own = Value::Object(engine.to_object(call.this)?);
        let join = engine.get(own, names::JOIN)?;
        if engine.is_callable(join) {
            return engine.call(join, own, &[]);
        }
        engine.tag_text(own)
    }),
    method("with", 2, |engine, call| {
        let subject = engine.list_subject(call)?;
        let place = engine.argument(call, 0);
        let mut place = engine.to_whole(place)?;
        if place < 0.0 {
            place += subject.1;
        }
        if place < 0.0 || place >= subject.1 {
            return Err(engine.out_of_range("Invalid index"));
        }
        let mut values = engine.all_items(subject)?;
        values[numbers::to_usize(place)] = engine.argument(call, 1);
        Ok(engine.array(values))
    }),
];

pub fn item_at(engine: &mut Engine, (object, length): Subject, call: &Call) -> Done<Value> {
    let place = engine.argument(call, 0);
    let mut place = engine.to_whole(place)?;
    if place < 0.0 {
        place += length;
    }
    if place < 0.0 || place >= length {
        return Ok(Value::Undefined);
    }
    engine.at(object, place)
}

pub fn every(engine: &mut Engine, subject: Subject, call: &Call) -> Done<Value> {
    let found = engine.each_item(subject, call, |engine, _, answer, _| {
        Ok((!engine.is_true(answer)).then_some(Value::Bool(false)))
    })?;
    Ok(found.unwrap_or(Value::Bool(true)))
}

pub fn some(engine: &mut Engine, subject: Subject, call: &Call) -> Done<Value> {
    let found = engine.each_item(subject, call, |engine, _, answer, _| {
        Ok(engine.is_true(answer).then_some(Value::Bool(true)))
    })?;
    Ok(found.unwrap_or(Value::Bool(false)))
}

pub fn for_each(engine: &mut Engine, subject: Subject, call: &Call) -> Done<Value> {
    engine.each_item(subject, call, |_, _, _, _| Ok(None))?;
    Ok(Value::Undefined)
}

pub fn includes(engine: &mut Engine, (object, length): Subject, call: &Call) -> Done<Value> {
    let (sought, start) = (engine.argument(call, 0), engine.argument(call, 1));
    if length == 0.0 {
        return Ok(Value::Bool(false));
    }
    let mut place = engine.place_in(start, length, 0.0)?;
    while place < length {
        let value = engine.at(object, place)?;
        if engine.is_same_or_zero(value, sought) {
            return Ok(Value::Bool(true));
        }
        place += 1.0;
        engine.count_step()?;
    }
    Ok(Value::Bool(false))
}

pub fn index_of(engine: &mut Engine, (object, length): Subject, call: &Call) -> Done<Value> {
    let (sought, start) = (engine.argument(call, 0), engine.argument(call, 1));
    if length == 0.0 {
        return Ok(Value::Number(-1.0));
    }
    let mut place = engine.place_in(start, length, 0.0)?;
    while place < length {
        if let Some(value) = engine.find_at(object, place)?
            && engine.are_same(value, sought)
        {
            return Ok(Value::Number(place));
        }
        place += 1.0;
        engine.count_step()?;
    }
    Ok(Value::Number(-1.0))
}

pub fn last_index_of(engine: &mut Engine, (object, length): Subject, call: &Call) -> Done<Value> {
    let sought = engine.argument(call, 0);
    if length == 0.0 {
        return Ok(Value::Number(-1.0));
    }
    let mut place = length - 1.0;
    if call.count > 1 {
        let start = engine.argument(call, 1);
        let start = engine.to_whole(start)?;
        place = if start < 0.0 {
            length + start
        } else {
            place.min(start)
        };
    }
    while place >= 0.0 {
        if let Some(value) = engine.find_at(object, place)?
            && engine.are_same(value, sought)
        {
            return Ok(Value::Number(place));
        }
        place -= 1.0;
        engine.count_step()?;
    }
    Ok(Value::Number(-1.0))
}

pub fn join(engine: &mut Engine, subject: Subject, call: &Call) -> Done<Value> {
    let between = match engine.argument(call, 0) {
        Value::Undefined => Letters::of(","),
        between => engine.letters(between)?,
    };
    engine.join_list(subject, Ok(&between))
}

pub fn reverse(engine: &mut Engine, (object, length): Subject, _: &Call) -> Done<Value> {
    let (mut low, mut high) = (0.0, length - 1.0);
    while low < high {
        let one = engine.find_at(object, low)?;
        let two = engine.find_at(object, high)?;
        for (place, old, value) in [(low, one, two), (high, two, one)] {
            if let Some(value) = value {
                engine.set_at(object, place, value)?;
            } else if old.is_some() {
                engine.delete_at(object, place)?;
            }
        }
        low += 1.0;
        high -= 1.0;
        engine.count_step()?;
    }
    Ok(Value::Object(object))
}

pub fn copy_within(engine: &mut Engine, (object, length): Subject, call: &Call) -> Done<Value> {
    let to = engine.argument(call, 0);
    let to = engine.place_in(to, length, 0.0)?;
    let start = engine.argument(call, 1);
    let start = engine.place_in(start, length, 0.0)?;
    let end = engine.argument(call, 2);
    let end = engine.place_in(end, length, length)?;
    let mut count = (end - start).min(length - to);
    if let Kind::View(_) = engine.heap.object(object).kind {
        let Some(now) = engine.view_length(object) else {
            return Err(engine.wrong("The buffer of this typed array is gone"));
        };
        let now = numbers::from_usize(now);
        count = count.min(now - start).min(now - to);
    }
    engine.move_items(object, start, to, count)?;
    Ok(Value::Object(object))
}

pub fn prepare(engine: &mut Engine) {
    let parent = engine.known(Known::Object);
    let prototype = engine.heap.plain(Some(parent), Kind::Array);
    engine.set_known(Known::Array, prototype);
    let class = engine.add_class(&ARRAY, prototype, STATICS, METHODS);
    engine.add_species(class);
    engine.add_methods(prototype, SHARED);
    engine.add_global("Array", Value::Object(class));
    engine.set_known(Known::ArrayClass, class);
    let values = engine.heap.atoms.intern("values");
    if let Some(value @ Value::Object(function)) = engine.own_data(prototype, values) {
        engine.set_known(Known::ArrayValues, function);
        engine
            .heap
            .add_slot(prototype, names::ITERATOR, value, Flags::HIDDEN);
    }
    let hidden = engine.heap.plain(None, Kind::Plain);
    for name in [
        "at",
        "copyWithin",
        "entries",
        "fill",
        "find",
        "findIndex",
        "findLast",
        "findLastIndex",
        "flat",
        "flatMap",
        "includes",
        "keys",
        "toReversed",
        "toSorted",
        "toSpliced",
        "values",
    ] {
        engine.add_value(hidden, name, Value::Bool(true), Flags::ALL);
    }
    let hidden = Value::Object(hidden);
    engine
        .heap
        .add_slot(prototype, names::UNSCOPABLES, hidden, Flags::OPEN);
}

impl Engine {
    pub fn list_subject(&mut self, call: &Call) -> Done<Subject> {
        let object = self.to_object(call.this)?;
        Ok((object, self.length_of(object)?))
    }

    fn list_holder(&mut self, call: &Call) -> Done<Subject> {
        Ok((self.to_object(call.this)?, 0.0))
    }

    fn dense(&self, value: Value) -> Option<ObjectRef> {
        let Value::Object(object) = value else {
            return None;
        };
        let here = self.heap.object(object);
        let is_dense = matches!(here.kind, Kind::Array)
            && here.length as usize == here.elements.len()
            && !here.is_closed
            && !here.is_fixed
            && self.is_plain_array(object)
            && here.elements.first() != Some(&Value::Hole)
            && here.elements.last() != Some(&Value::Hole);
        is_dense.then_some(object)
    }

    fn number_key(&mut self, place: f64) -> Atom {
        if let Some(atom) = numbers::to_index(place).and_then(Atom::of_index) {
            return atom;
        }
        let letters = numbers::letters_of(place);
        self.heap.atoms.intern_letters(&letters)
    }

    pub fn at(&mut self, object: ObjectRef, place: f64) -> Done<Value> {
        let index = numbers::to_usize(place);
        if let Some(value) = self.heap.object(object).elements.get(index)
            && *value != Value::Hole
        {
            return Ok(*value);
        }
        self.item(Value::Object(object), Value::Number(place))
    }

    pub fn find_at(&mut self, object: ObjectRef, place: f64) -> Done<Option<Value>> {
        let index = numbers::to_usize(place);
        if let Some(value) = self.heap.object(object).elements.get(index)
            && *value != Value::Hole
        {
            return Ok(Some(*value));
        }
        let key = self.number_key(place);
        if !self.has(object, key)? {
            return Ok(None);
        }
        self.get(Value::Object(object), key).map(Some)
    }

    pub fn set_at(&mut self, object: ObjectRef, place: f64, value: Value) -> Done<()> {
        self.set_item(Value::Object(object), Value::Number(place), value, true)
    }

    pub fn define_at(&mut self, object: ObjectRef, place: f64, value: Value) -> Done<()> {
        let index = numbers::to_usize(place);
        let here = self.heap.object(object);
        if matches!(here.kind, Kind::Array)
            && here.elements.len() == index
            && here.length as usize <= index
            && !here.is_closed
            && !here.is_fixed
        {
            self.append(object, value);
            return Ok(());
        }
        let key = self.number_key(place);
        self.define_or_throw(object, key, value, Flags::ALL)
    }

    fn delete_at(&mut self, object: ObjectRef, place: f64) -> Done<()> {
        let key = self.number_key(place);
        if self.delete(object, key)? {
            return Ok(());
        }
        let text = alloc::format!("Cannot delete property '{}'", numbers::text_of(place));
        Err(self.wrong(&text))
    }

    fn sized_array(&mut self, length: f64) -> Done<Value> {
        if length > f64::from(u32::MAX) {
            return Err(self.out_of_range("Invalid array length"));
        }
        let array = self.array(Vec::new());
        if let Value::Object(object) = array
            && length <= MOST_ITEMS
        {
            self.heap.object_mut(object).length = numbers::to_u32(length);
        } else {
            self.set(array, names::LENGTH, Value::Number(length))?;
        }
        Ok(array)
    }

    fn list_like(&mut self, object: ObjectRef, length: f64) -> Done<ObjectRef> {
        let mut class = Value::Undefined;
        if self.is_array(Value::Object(object))? {
            class = self.get(Value::Object(object), names::CONSTRUCTOR)?;
            if let Value::Object(_) = class {
                class = self.get(class, names::SPECIES)?;
                if class == Value::Null {
                    class = Value::Undefined;
                }
            }
        }
        let own = Value::Object(self.known(Known::ArrayClass));
        let result = if class == Value::Undefined || class == own {
            self.sized_array(length)?
        } else {
            self.make(class, &[Value::Number(length)])?
        };
        self.object_argument(result)
    }

    fn spreadable(&mut self, value: Value) -> Done<Option<ObjectRef>> {
        let Value::Object(object) = value else {
            return Ok(None);
        };
        let is_on = self.get(value, names::IS_SPREADABLE)?;
        let is_on = if is_on == Value::Undefined {
            self.is_array(value)?
        } else {
            self.is_true(is_on)
        };
        Ok(is_on.then_some(object))
    }

    fn copy_items(
        &mut self,
        from: ObjectRef,
        start: f64,
        count: f64,
        to: ObjectRef,
        at: f64,
    ) -> Done<()> {
        let (first, size) = (numbers::to_usize(start), numbers::to_usize(count));
        let target = self.heap.object(to);
        let is_new = matches!(target.kind, Kind::Array)
            && target.elements.len() == numbers::to_usize(at)
            && target.shape == self.heap.shapes.find_root(self.known(Known::Array))
            && !target.is_closed
            && !target.is_fixed;
        if is_new
            && self.dense(Value::Object(from)).is_some()
            && let Some(part) = self.heap.object(from).elements.get(first..first + size)
        {
            let part = part.to_vec();
            self.heap.count(size * size_of::<Value>());
            let target = self.heap.object_mut(to);
            target.elements.extend(part);
            let length = u32::try_from(target.elements.len()).unwrap_or(u32::MAX);
            target.length = target.length.max(length);
            return Ok(());
        }
        let mut step = 0.0;
        while step < count {
            if let Some(value) = self.find_at(from, start + step)? {
                self.define_at(to, at + step, value)?;
            }
            step += 1.0;
            self.count_step()?;
        }
        Ok(())
    }

    fn move_items(&mut self, object: ObjectRef, from: f64, to: f64, count: f64) -> Done<()> {
        let is_back = from < to;
        let mut step = 0.0;
        while step < count {
            let place = if is_back { count - 1.0 - step } else { step };
            match self.find_at(object, from + place)? {
                Some(value) => self.set_at(object, to + place, value)?,
                None => self.delete_at(object, to + place)?,
            }
            step += 1.0;
            self.count_step()?;
        }
        Ok(())
    }

    pub fn each_item(
        &mut self,
        (object, length): Subject,
        call: &Call,
        mut work: impl FnMut(&mut Self, Value, Value, f64) -> Done<Option<Value>>,
    ) -> Done<Option<Value>> {
        let (function, this) = (self.argument(call, 0), self.argument(call, 1));
        self.callable(function)?;
        let mut place = 0.0;
        while place < length {
            let kept = self.heap.kept.len();
            if let Some(value) = self.find_at(object, place)? {
                let values = [value, Value::Number(place), Value::Object(object)];
                let answer = self.call(function, this, &values)?;
                if let Some(found) = work(self, value, answer, place)? {
                    return Ok(Some(found));
                }
            }
            self.heap.kept.truncate(kept);
            place += 1.0;
            self.count_step()?;
        }
        Ok(None)
    }

    pub fn search_list(
        &mut self,
        (object, length): Subject,
        call: &Call,
        is_forward: bool,
        wants_place: bool,
    ) -> Done<Value> {
        let (function, this) = (self.argument(call, 0), self.argument(call, 1));
        self.callable(function)?;
        let mut step = 0.0;
        while step < length {
            let place = if is_forward {
                step
            } else {
                length - 1.0 - step
            };
            let value = self.at(object, place)?;
            let values = [value, Value::Number(place), Value::Object(object)];
            let answer = self.call(function, this, &values)?;
            if self.is_true(answer) {
                return Ok(if wants_place {
                    Value::Number(place)
                } else {
                    value
                });
            }
            step += 1.0;
            self.count_step()?;
        }
        Ok(if wants_place {
            Value::Number(-1.0)
        } else {
            Value::Undefined
        })
    }

    pub fn reduce_list(
        &mut self,
        (object, length): Subject,
        call: &Call,
        is_back: bool,
    ) -> Done<Value> {
        let function = self.argument(call, 0);
        self.callable(function)?;
        let mut sum = (call.count > 1).then(|| self.argument(call, 1));
        let mut step = 0.0;
        while step < length {
            let place = if is_back { length - 1.0 - step } else { step };
            step += 1.0;
            self.count_step()?;
            let Some(value) = self.find_at(object, place)? else {
                continue;
            };
            sum = Some(match sum {
                None => value,
                Some(sum) => {
                    let values = [sum, value, Value::Number(place), Value::Object(object)];
                    self.call(function, Value::Undefined, &values)?
                }
            });
        }
        match sum {
            Some(sum) => Ok(sum),
            None => Err(self.wrong("Reduce of empty array with no initial value")),
        }
    }

    pub fn join_list(
        &mut self,
        (object, length): Subject,
        between: Result<&Letters, [Value; 2]>,
    ) -> Done<Value> {
        if self.joining.contains(&object) {
            return Ok(self.heap.str(""));
        }
        self.joining.push(object);
        let result = self.join_items(object, length, between);
        self.joining.pop();
        result
    }

    fn join_items(
        &mut self,
        object: ObjectRef,
        length: f64,
        between: Result<&Letters, [Value; 2]>,
    ) -> Done<Value> {
        let comma = Letters::of(",");
        let mut all = Builder::default();
        let mut place = 0.0;
        while place < length {
            if place > 0.0 {
                all.push(between.unwrap_or(&comma));
            }
            let mut value = self.at(object, place)?;
            if !value.is_nothing() {
                if let Err(words) = between {
                    value = self.invoke(value, "toLocaleString", &words)?;
                }
                let letters = self.letters(value)?;
                all.push(&letters);
            }
            if all.len() > crate::heap::MOST_LETTERS || !self.heap.has_room(all.len()) {
                return Err(self.out_of_range("Invalid string length"));
            }
            place += 1.0;
            self.count_step()?;
        }
        Ok(self.heap.text(all.finish()))
    }

    fn flatten(
        &mut self,
        (object, length): Subject,
        depth: f64,
        into: ObjectRef,
        count: &mut f64,
    ) -> Done<()> {
        let mut place = 0.0;
        while place < length {
            if let Some(value) = self.find_at(object, place)? {
                if depth > 0.0
                    && self.is_array(value)?
                    && let Value::Object(inner) = value
                {
                    let length = self.length_of(inner)?;
                    self.deeper(|engine| {
                        engine.flatten((inner, length), depth - 1.0, into, count)
                    })?;
                } else {
                    self.define_at(into, *count, value)?;
                    *count += 1.0;
                }
            }
            place += 1.0;
            self.count_step()?;
        }
        Ok(())
    }

    pub fn comparer(&mut self, call: &Call) -> Done<Value> {
        let compare = self.argument(call, 0);
        if compare != Value::Undefined && !self.is_callable(compare) {
            let text = "The comparison function must be either a function or undefined";
            return Err(self.wrong(text));
        }
        Ok(compare)
    }

    pub const fn room_to_hold(&mut self, values: &[Value]) -> Done<()> {
        if values.len().is_multiple_of(1024) && !self.heap.has_room(size_of_val(values)) {
            return Err(Thrown::Stop(Stop::TooBig));
        }
        Ok(())
    }

    pub fn all_items(&mut self, (object, length): Subject) -> Done<Vec<Value>> {
        if length > f64::from(u32::MAX) {
            return Err(self.out_of_range("Invalid array length"));
        }
        let mut values = Vec::new();
        let mut place = 0.0;
        while place < length {
            values.push(self.at(object, place)?);
            self.room_to_hold(&values)?;
            place += 1.0;
            self.count_step()?;
        }
        Ok(values)
    }

    fn splice_range(&mut self, call: &Call, length: f64) -> Done<(f64, f64)> {
        let start = self.argument(call, 0);
        let start = self.place_in(start, length, 0.0)?;
        let skipped = match call.count {
            0 => 0.0,
            1 => length - start,
            _ => {
                let count = self.argument(call, 1);
                self.to_whole(count)?.clamp(0.0, length - start)
            }
        };
        Ok((start, skipped))
    }
}
