use super::{class, method};
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::{Helper, HelperKind, Kind, Walk, Way};
use crate::run::{Call, Done, Engine, Known, Native};
use crate::shape::Flags;
use alloc::boxed::Box;
use alloc::vec::Vec;

static ITERATOR: Native = class("Iterator", 0, |engine, call| match call.new_target {
    Some(new_target) if new_target != call.function => {
        let prototype = engine.prototype_of(new_target, Known::Iterator)?;
        let object = engine.heap.plain(Some(prototype), Kind::Plain);
        Ok(Value::Object(object))
    }
    _ => Err(engine.wrong("Abstract class Iterator not directly constructable")),
});

static THIS: &[Native] = &[method("[Symbol.iterator]", 0, |_, call| Ok(call.this))];

static ASYNC_THIS: &[Native] = &[method("[Symbol.asyncIterator]", 0, |_, call| Ok(call.this))];

static STATICS: &[Native] = &[method("from", 1, |engine, call| {
    let value = engine.argument(call, 0);
    if !matches!(value, Value::Object(_) | Value::Text(_)) {
        return Err(engine.wrong("Iterator.from called on a value that is not an object"));
    }
    let (iterator, next) = engine.flat_iterator(value)?;
    let class = Value::Object(engine.known(Known::IteratorClass));
    if engine.is_plain_instance(iterator, class)? {
        return Ok(iterator);
    }
    Ok(engine.helper(iterator, next, Value::Undefined, HelperKind::Wrapped, 0.0))
})];

static METHODS: &[Native] = &[
    method("reduce", 1, |engine, call| {
        let (iterator, work) = engine.walked(call)?;
        let next = engine.get(iterator, names::NEXT)?;
        let mut place = 0.0;
        let mut sum = engine.argument(call, 1);
        if call.count < 2 {
            place = 1.0;
            sum = match engine.step_of(iterator, next)? {
                Some(value) => value,
                None => return Err(engine.wrong("Reduce of empty iterator with no initial value")),
            };
        }
        let cell = engine.heap.cell(sum);
        engine.each_of(iterator, next, &mut |engine, value| {
            let sum = engine.heap.in_cell(cell);
            let values = [sum, value, Value::Number(place)];
            let sum = engine.call(work, Value::Undefined, &values)?;
            engine.heap.set_cell(cell, sum);
            place += 1.0;
            Ok(true)
        })?;
        Ok(engine.heap.in_cell(cell))
    }),
    method("toArray", 0, |engine, call| {
        let iterator = Value::Object(engine.object_argument(call.this)?);
        let next = engine.get(iterator, names::NEXT)?;
        let result = engine.array(Vec::new());
        engine.each_of(iterator, next, &mut |engine, value| {
            if let Value::Object(result) = result {
                engine.append(result, value);
            }
            Ok(true)
        })?;
        Ok(result)
    }),
    method("forEach", 1, |engine, call| {
        engine.search(call, |_, _, _| None)?;
        Ok(Value::Undefined)
    }),
    method("some", 1, |engine, call| {
        let found = engine.search(call, |engine, _, answer| {
            engine.is_true(answer).then_some(Value::Bool(true))
        })?;
        Ok(found.unwrap_or(Value::Bool(false)))
    }),
    method("every", 1, |engine, call| {
        let found = engine.search(call, |engine, _, answer| {
            (!engine.is_true(answer)).then_some(Value::Bool(false))
        })?;
        Ok(found.unwrap_or(Value::Bool(true)))
    }),
    method("find", 1, |engine, call| {
        let found = engine.search(call, |engine, value, answer| {
            engine.is_true(answer).then_some(value)
        })?;
        Ok(found.unwrap_or_default())
    }),
    method("map", 1, |engine, call| {
        engine.helper_by(call, HelperKind::Map)
    }),
    method("filter", 1, |engine, call| {
        engine.helper_by(call, HelperKind::Filter)
    }),
    method("flatMap", 1, |engine, call| {
        engine.helper_by(call, HelperKind::FlatMap)
    }),
    method("take", 1, |engine, call| {
        engine.helper_with_limit(call, HelperKind::Take)
    }),
    method("drop", 1, |engine, call| {
        engine.helper_with_limit(call, HelperKind::Drop)
    }),
    method("get [Symbol.toStringTag]", 0, |engine, _| {
        Ok(engine.heap.str("Iterator"))
    }),
    method("set [Symbol.toStringTag]", 1, |engine, call| {
        engine.replace_field(call, names::TO_STRING_TAG)
    }),
    method("get constructor", 0, |engine, _| {
        Ok(Value::Object(engine.known(Known::IteratorClass)))
    }),
    method("set constructor", 1, |engine, call| {
        engine.replace_field(call, names::CONSTRUCTOR)
    }),
];

static ARRAY_STEPS: &[Native] = &[method("next", 0, |engine, call| {
    if let Value::Object(object) = call.this
        && let Kind::Walk(walk) = &engine.heap.object(object).kind
        && let Walk::Array { .. } = **walk
    {
        let value = engine.array_step(object)?;
        return Ok(engine.step_result(value));
    }
    Err(engine.wrong("next method called on incompatible receiver"))
})];

static TEXT_STEPS: &[Native] = &[method("next", 0, |engine, call| {
    let state = engine.walk_state(call.this, |walk| match walk {
        Walk::Text { text, place } => Some((*text, *place)),
        _ => None,
    })?;
    let letters = engine.heap.letters(state.0);
    let Some((letter, size)) = letters.letter_at(state.1) else {
        return Ok(engine.step_result(None));
    };
    engine.walk_state(call.this, |walk| {
        if let Walk::Text { place, .. } = walk {
            *place += size;
        }
        Some(())
    })?;
    let value = engine.letter_text(letter);
    Ok(engine.step_result(Some(value)))
})];

static HELPER_STEPS: &[Native] = &[
    method("next", 0, |engine, call| {
        let value = engine.helper_next(call.this)?;
        Ok(engine.step_result(value))
    }),
    method("return", 0, |engine, call| {
        engine.helper_return(call.this)?;
        Ok(engine.result(Value::Undefined, true))
    }),
];

static WRAPPED_STEPS: &[Native] = &[
    method("next", 0, |engine, call| {
        let (source, next) = engine.walk_state(call.this, |walk| match walk {
            Walk::Helper(helper) => Some((helper.source, helper.next)),
            _ => None,
        })?;
        engine.call(next, source, &[])
    }),
    method("return", 0, |engine, call| {
        let source = engine.walk_state(call.this, |walk| match walk {
            Walk::Helper(helper) => Some(helper.source),
            _ => None,
        })?;
        match engine.method_of(source, names::RETURN)? {
            Some(method) => engine.call(method, source, &[]),
            None => Ok(engine.result(Value::Undefined, true)),
        }
    }),
];

static GENERATOR_STEPS: &[Native] = &[
    method("next", 1, |engine, call| {
        engine.ask_generator(call, Way::Next)
    }),
    method("return", 1, |engine, call| {
        engine.ask_generator(call, Way::Return)
    }),
    method("throw", 1, |engine, call| {
        engine.ask_generator(call, Way::Throw)
    }),
];

static ASYNC_GENERATOR_STEPS: &[Native] = &[
    method("next", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.ask_async(call.this, Way::Next, value)
    }),
    method("return", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.ask_async(call.this, Way::Return, value)
    }),
    method("throw", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.ask_async(call.this, Way::Throw, value)
    }),
];

static SYNC_STEPS: &[Native] = &[
    method("next", 1, |engine, call| {
        let (iterator, next) = engine.sync_pair(call.this);
        let values = engine.arguments(call, 0);
        let result = engine.call(next, iterator, &values);
        engine.continue_sync(result, iterator, true)
    }),
    method("return", 1, |engine, call| {
        let (iterator, _) = engine.sync_pair(call.this);
        let values = engine.arguments(call, 0);
        let method = engine.method_of(iterator, names::RETURN);
        let result = match method {
            Ok(Some(method)) => engine.call(method, iterator, &values),
            Ok(None) => {
                let value = values.first().copied().unwrap_or_default();
                let promise = engine.new_promise();
                let result = engine.result(value, true);
                engine.resolve(promise, result)?;
                return Ok(Value::Object(promise));
            }
            Err(thrown) => Err(thrown),
        };
        engine.continue_sync(result, iterator, false)
    }),
    method("throw", 1, |engine, call| {
        let (iterator, _) = engine.sync_pair(call.this);
        let values = engine.arguments(call, 0);
        let method = engine.method_of(iterator, names::THROW);
        let result = match method {
            Ok(Some(method)) => engine.call(method, iterator, &values),
            Ok(None) => match engine.close_iterator(iterator) {
                Ok(()) => Err(engine.wrong("The iterator does not provide a 'throw' method")),
                Err(thrown) => Err(thrown),
            },
            Err(thrown) => Err(thrown),
        };
        engine.continue_sync(result, iterator, true)
    }),
];

pub fn prepare(engine: &mut Engine) {
    let prototype = engine.fresh_prototype(Known::Iterator, Known::Object);
    let class = engine.native(&ITERATOR, &[]);
    engine.own(class, names::NAME).ok();
    let value = Value::Object(prototype);
    engine
        .heap
        .add_slot(class, names::PROTOTYPE, value, Flags::NONE);
    engine.set_known(Known::IteratorClass, class);
    engine.add_methods(class, STATICS);
    engine.add_methods(prototype, THIS);
    engine.add_methods(prototype, METHODS);
    engine.add_global("Iterator", Value::Object(class));
    let walks: [(Known, &str, &'static [Native]); 5] = [
        (Known::ArrayIterator, "Array Iterator", ARRAY_STEPS),
        (Known::TextIterator, "String Iterator", TEXT_STEPS),
        (Known::HelperIterator, "Iterator Helper", HELPER_STEPS),
        (Known::WrappedIterator, "", WRAPPED_STEPS),
        (Known::Generator, "Generator", GENERATOR_STEPS),
    ];
    for (known, tag, methods) in walks {
        let prototype = engine.fresh_prototype(known, Known::Iterator);
        engine.add_methods(prototype, methods);
        if !tag.is_empty() {
            engine.add_tag(prototype, tag);
        }
        if known == Known::ArrayIterator
            && let Some(Value::Object(next)) = engine.own_data(prototype, names::NEXT)
        {
            engine.set_known(Known::ArrayNext, next);
        }
    }
    let prototype = engine.fresh_prototype(Known::AsyncIterator, Known::Object);
    engine.add_methods(prototype, ASYNC_THIS);
    let prototype = engine.fresh_prototype(Known::AsyncGenerator, Known::AsyncIterator);
    engine.add_methods(prototype, ASYNC_GENERATOR_STEPS);
    engine.add_tag(prototype, "AsyncGenerator");
    let prototype = engine.fresh_prototype(Known::AsyncFromSync, Known::AsyncIterator);
    engine.add_methods(prototype, SYNC_STEPS);
    let pairs = [
        (Known::Generator, Known::GeneratorFunction),
        (Known::AsyncGenerator, Known::AsyncGeneratorFunction),
    ];
    for (prototype, function) in pairs {
        let (prototype, function) = (engine.known(prototype), engine.known(function));
        let (own, above) = (Value::Object(prototype), Value::Object(function));
        engine
            .heap
            .add_slot(function, names::PROTOTYPE, own, Flags::OPEN);
        engine
            .heap
            .add_slot(prototype, names::CONSTRUCTOR, above, Flags::OPEN);
    }
}

impl Engine {
    pub fn walk_state<T>(
        &mut self,
        value: Value,
        pick: impl FnOnce(&mut Walk) -> Option<T>,
    ) -> Done<T> {
        let found = match value {
            Value::Object(object) => match &mut self.heap.object_mut(object).kind {
                Kind::Walk(walk) => pick(walk),
                _ => None,
            },
            _ => None,
        };
        match found {
            Some(found) => Ok(found),
            None => Err(self.wrong("Method called on an incompatible receiver")),
        }
    }

    pub fn step_result(&mut self, value: Option<Value>) -> Value {
        self.result(value.unwrap_or_default(), value.is_none())
    }

    pub fn letter_text(&mut self, letter: u32) -> Value {
        if let Ok(unit) = u16::try_from(letter) {
            self.heap.unit(unit)
        } else {
            let mut text = crate::letters::Builder::default();
            text.push_letter(letter);
            self.heap.text(text.finish())
        }
    }

    fn sync_pair(&self, value: Value) -> (Value, Value) {
        match value {
            Value::Object(object) => match self.heap.object(object).elements[..] {
                [iterator, next] => (iterator, next),
                _ => (Value::Undefined, Value::Undefined),
            },
            _ => (Value::Undefined, Value::Undefined),
        }
    }

    fn ask_generator(&mut self, call: &Call, way: Way) -> Done<Value> {
        let value = self.argument(call, 0);
        if let Value::Object(object) = call.this
            && let Kind::Generator(generator) = &self.heap.object(object).kind
            && !generator.is_async
        {
            return self.generator_step(object, way, value);
        }
        Err(self.wrong("next method called on incompatible receiver"))
    }

    fn replace_field(&mut self, call: &Call, name: crate::atoms::Atom) -> Done<Value> {
        let object = self.object_argument(call.this)?;
        if object == self.known(Known::Iterator) {
            return Err(self.wrong("Cannot assign to this property"));
        }
        let value = self.argument(call, 0);
        if self.own(object, name)?.is_some() {
            self.set(call.this, name, value)?;
        } else {
            self.define_or_throw(object, name, value, Flags::ALL)?;
        }
        Ok(Value::Undefined)
    }

    fn walked(&mut self, call: &Call) -> Done<(Value, Value)> {
        let iterator = Value::Object(self.object_argument(call.this)?);
        let work = self.argument(call, 0);
        match self.callable(work) {
            Ok(work) => Ok((iterator, work)),
            Err(thrown) => Err(self.close_after(iterator, thrown)),
        }
    }

    fn search(
        &mut self,
        call: &Call,
        check: fn(&Self, Value, Value) -> Option<Value>,
    ) -> Done<Option<Value>> {
        let (iterator, work) = self.walked(call)?;
        let next = self.get(iterator, names::NEXT)?;
        let mut place = 0.0;
        let mut found = None;
        self.each_of(iterator, next, &mut |engine, value| {
            let values = [value, Value::Number(place)];
            let answer = engine.call(work, Value::Undefined, &values)?;
            place += 1.0;
            found = check(engine, value, answer);
            Ok(found.is_none())
        })?;
        Ok(found)
    }

    fn flat_iterator(&mut self, value: Value) -> Done<(Value, Value)> {
        let method = self.method_of(value, names::ITERATOR)?;
        let iterator = match method {
            Some(method) => self.call(method, value, &[])?,
            None => value,
        };
        self.with_next(iterator)
    }

    fn helper(
        &mut self,
        source: Value,
        next: Value,
        call: Value,
        kind: HelperKind,
        left: f64,
    ) -> Value {
        let helper = Helper {
            source,
            next,
            call,
            inner: None,
            left,
            count: 0.0,
            kind,
            is_done: false,
            is_running: false,
            is_started: false,
        };
        let known = if kind == HelperKind::Wrapped {
            Known::WrappedIterator
        } else {
            Known::HelperIterator
        };
        self.walk(known, Walk::Helper(Box::new(helper)))
    }

    fn helper_by(&mut self, call: &Call, kind: HelperKind) -> Done<Value> {
        let (iterator, work) = self.walked(call)?;
        let next = self.get(iterator, names::NEXT)?;
        Ok(self.helper(iterator, next, work, kind, 0.0))
    }

    fn helper_with_limit(&mut self, call: &Call, kind: HelperKind) -> Done<Value> {
        let iterator = Value::Object(self.object_argument(call.this)?);
        let limit = self.argument(call, 0);
        let limit = match self.to_number(limit) {
            Ok(limit) => limit,
            Err(thrown) => return Err(self.close_after(iterator, thrown)),
        };
        let whole = crate::numbers::to_whole(limit);
        if limit.is_nan() || whole < 0.0 || whole.is_finite() && whole > 9_007_199_254_740_991.0 {
            let thrown = self.out_of_range("The limit must be a positive number");
            return Err(self.close_after(iterator, thrown));
        }
        let next = self.get(iterator, names::NEXT)?;
        Ok(self.helper(iterator, next, Value::Undefined, kind, whole))
    }

    fn with_helper<T>(&mut self, value: Value, pick: impl FnOnce(&mut Helper) -> T) -> Done<T> {
        self.walk_state(value, |walk| match walk {
            Walk::Helper(helper) if helper.kind != HelperKind::Wrapped => Some(pick(helper)),
            _ => None,
        })
    }

    fn helper_next(&mut self, value: Value) -> Done<Option<Value>> {
        let (is_running, is_done) =
            self.with_helper(value, |helper| (helper.is_running, helper.is_done))?;
        if is_running {
            return Err(self.wrong("Generator is already running"));
        }
        if is_done {
            return Ok(None);
        }
        self.with_helper(value, |helper| {
            helper.is_running = true;
            helper.is_started = true;
        })?;
        let result = self.helper_step(value);
        let is_over = !matches!(result, Ok(Some(_)));
        self.with_helper(value, |helper| {
            helper.is_running = false;
            helper.is_done |= is_over;
        })?;
        result
    }

    fn helper_step(&mut self, own: Value) -> Done<Option<Value>> {
        loop {
            self.count_step()?;
            let (source, next, work, kind) = self.with_helper(own, |helper| {
                (helper.source, helper.next, helper.call, helper.kind)
            })?;
            if let Some((inner, inner_next)) = self.with_helper(own, |helper| helper.inner)? {
                match self.step_of(inner, inner_next) {
                    Ok(Some(value)) => return Ok(Some(value)),
                    Ok(None) => self.with_helper(own, |helper| helper.inner = None)?,
                    Err(thrown) => return Err(self.close_after(source, thrown)),
                }
            }
            let left = self.with_helper(own, |helper| helper.left)?;
            if kind == HelperKind::Take {
                if left < 1.0 {
                    self.close_iterator(source)?;
                    return Ok(None);
                }
                self.with_helper(own, |helper| helper.left -= 1.0)?;
            }
            let Some(value) = self.step_of(source, next)? else {
                return Ok(None);
            };
            if kind == HelperKind::Take {
                return Ok(Some(value));
            }
            if kind == HelperKind::Drop {
                if left < 1.0 {
                    return Ok(Some(value));
                }
                self.with_helper(own, |helper| helper.left -= 1.0)?;
                continue;
            }
            let count = self.with_helper(own, |helper| {
                helper.count += 1.0;
                helper.count - 1.0
            })?;
            let values = [value, Value::Number(count)];
            let answer = match self.call(work, Value::Undefined, &values) {
                Ok(answer) => answer,
                Err(thrown) => return Err(self.close_after(source, thrown)),
            };
            match kind {
                HelperKind::Map => return Ok(Some(answer)),
                HelperKind::Filter if self.is_true(answer) => return Ok(Some(value)),
                HelperKind::FlatMap => {
                    let inner = if matches!(answer, Value::Object(_)) {
                        self.flat_iterator(answer)
                    } else {
                        Err(self.wrong("flatMap must return an iterable object"))
                    };
                    match inner {
                        Ok(pair) => self.with_helper(own, |helper| helper.inner = Some(pair))?,
                        Err(thrown) => return Err(self.close_after(source, thrown)),
                    }
                }
                _ => {}
            }
        }
    }

    fn helper_return(&mut self, value: Value) -> Done<()> {
        let (source, inner, is_done, is_running) = self.with_helper(value, |helper| {
            let all = (
                helper.source,
                helper.inner,
                helper.is_done,
                helper.is_running,
            );
            if !helper.is_running {
                helper.is_running = helper.is_started && !helper.is_done;
                helper.is_done = true;
            }
            all
        })?;
        if is_running {
            return Err(self.wrong("Generator is already running"));
        }
        if is_done {
            return Ok(());
        }
        let result = self.close_helper(source, inner);
        self.with_helper(value, |helper| helper.is_running = false)?;
        result
    }

    fn close_helper(&mut self, source: Value, inner: Option<(Value, Value)>) -> Done<()> {
        if let Some((inner, _)) = inner
            && let Err(thrown) = self.close_iterator(inner)
        {
            return Err(self.close_after(source, thrown));
        }
        self.close_iterator(source)
    }

    pub fn object_iterator(&mut self, holder: ObjectRef, what: crate::object::Walked) -> Value {
        let walk = Walk::Array {
            holder: Value::Object(holder),
            place: 0,
            what,
        };
        self.walk(Known::ArrayIterator, walk)
    }
}
