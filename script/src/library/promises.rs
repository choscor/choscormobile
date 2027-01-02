use super::{class, method};
use crate::heap::Value;
use crate::names;
use crate::object::{Kind, Reaction};
use crate::run::{Call, Capability, Done, Engine, Known, Native, Thrown};
use crate::shape::Flags;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wanted {
    All,
    Settled,
    Any,
    Race,
}

static PROMISE: Native = class("Promise", 1, |engine, call| {
    let class = engine.only_new(call)?;
    let work = engine.argument(call, 0);
    engine.callable(work)?;
    let prototype = engine.prototype_of(class, Known::Promise)?;
    let promise = engine.promise_with(prototype);
    let (resolve, reject) = engine.resolvers(promise);
    match engine.call(work, Value::Undefined, &[resolve, reject]) {
        Ok(_) => {}
        Err(Thrown::Value(error)) => {
            engine.call(reject, Value::Undefined, &[error])?;
        }
        Err(thrown) => return Err(thrown),
    }
    Ok(Value::Object(promise))
});

static STATICS: &[Native] = &[
    method("all", 1, |engine, call| engine.gather(call, Wanted::All)),
    method("allSettled", 1, |engine, call| {
        engine.gather(call, Wanted::Settled)
    }),
    method("any", 1, |engine, call| engine.gather(call, Wanted::Any)),
    method("race", 1, |engine, call| engine.gather(call, Wanted::Race)),
    method("reject", 1, |engine, call| {
        let capability = engine.capability(call.this)?;
        let value = engine.argument(call, 0);
        engine.call(capability.reject, Value::Undefined, &[value])?;
        Ok(capability.promise)
    }),
    method("resolve", 1, |engine, call| {
        engine.object_argument(call.this)?;
        let value = engine.argument(call, 0);
        engine.promise_by(call.this, value)
    }),
    method("try", 1, |engine, call| {
        engine.object_argument(call.this)?;
        let work = engine.argument(call, 0);
        let values = engine.arguments(call, 1);
        match engine.call(work, Value::Undefined, &values) {
            Ok(value) => engine.promise_by(call.this, value),
            Err(Thrown::Value(error)) => {
                let capability = engine.capability(call.this)?;
                engine.call(capability.reject, Value::Undefined, &[error])?;
                Ok(capability.promise)
            }
            Err(thrown) => Err(thrown),
        }
    }),
    method("withResolvers", 0, |engine, call| {
        let capability = engine.capability(call.this)?;
        let result = engine.new_object();
        for (name, value) in [
            (names::PROMISE, capability.promise),
            (names::RESOLVE, capability.resolve),
            (names::REJECT, capability.reject),
        ] {
            engine.heap.add_slot(result, name, value, Flags::ALL);
        }
        Ok(Value::Object(result))
    }),
];

static METHODS: &[Native] = &[
    method("catch", 1, |engine, call| {
        let broken = engine.argument(call, 0);
        engine.invoke(call.this, "then", &[Value::Undefined, broken])
    }),
    method("finally", 1, |engine, call| {
        let own = engine.object_argument(call.this)?;
        let other = Value::Object(engine.known(Known::PromiseClass));
        let class = engine.species(own, other)?;
        let work = engine.argument(call, 0);
        if !engine.is_callable(work) {
            return engine.invoke(call.this, "then", &[work, work]);
        }
        let kept = engine.native(&AFTER_KEPT, &[work, class]);
        let broken = engine.native(&AFTER_BROKEN, &[work, class]);
        let values = [Value::Object(kept), Value::Object(broken)];
        engine.invoke(call.this, "then", &values)
    }),
    method("then", 2, |engine, call| {
        let Value::Object(promise) = call.this else {
            return Err(engine.wrong("This is not a promise"));
        };
        if !matches!(engine.heap.object(promise).kind, Kind::Promise(_)) {
            return Err(engine.wrong("This is not a promise"));
        }
        let other = Value::Object(engine.known(Known::PromiseClass));
        let class = engine.species(promise, other)?;
        let (kept, broken) = (engine.argument(call, 0), engine.argument(call, 1));
        if class == other {
            return Ok(Value::Object(engine.then(promise, kept, broken)));
        }
        let capability = engine.capability(class)?;
        engine.react(
            promise,
            Reaction::Call {
                kept,
                broken,
                promise: None,
                resolve: capability.resolve,
                reject: capability.reject,
            },
        );
        Ok(capability.promise)
    }),
];

static AFTER_KEPT: Native = method("", 1, |engine, call| {
    let value = engine.argument(call, 0);
    engine.finish_finally(call, &super::GIVE, value)
});

static AFTER_BROKEN: Native = method("", 1, |engine, call| {
    let value = engine.argument(call, 0);
    engine.finish_finally(call, &THROW, value)
});

static THROW: Native = method("", 0, |engine, call| {
    Err(Thrown::Value(engine.data(call, 0)))
});

static COLLECT: Native = method("", 1, |engine, call| {
    let Value::Cell(used) = engine.data(call, 0) else {
        return Ok(Value::Undefined);
    };
    if engine.heap.in_cell(used) == Value::Bool(true) {
        return Ok(Value::Undefined);
    }
    engine.heap.set_cell(used, Value::Bool(true));
    let mut value = engine.argument(call, 0);
    if let Value::Bool(is_kept) = engine.data(call, 5) {
        let result = engine.new_object();
        let (status, name) = if is_kept {
            ("fulfilled", names::VALUE)
        } else {
            ("rejected", names::REASON)
        };
        let status = engine.heap.str(status);
        engine
            .heap
            .add_slot(result, names::STATUS, status, Flags::ALL);
        engine.heap.add_slot(result, name, value, Flags::ALL);
        value = Value::Object(result);
    }
    if let (Value::Object(all), Value::Number(place)) = (engine.data(call, 1), engine.data(call, 2))
    {
        let place = crate::numbers::to_usize(place);
        if let Some(slot) = engine.heap.object_mut(all).elements.get_mut(place) {
            *slot = value;
        }
    }
    let (count, all, finish) = (
        engine.data(call, 3),
        engine.data(call, 1),
        engine.data(call, 4),
    );
    engine.count_down(
        count,
        all,
        finish,
        engine.data(call, 6) == Value::Bool(true),
    )
});

pub fn prepare(engine: &mut Engine) {
    let class = engine.add_global_class(&PROMISE, Known::Promise, STATICS, METHODS);
    engine.add_species(class);
    engine.set_known(Known::PromiseClass, class);
    let prototype = engine.known(Known::Promise);
    engine.add_tag(prototype, "Promise");
}

impl Engine {
    pub fn promise_by(&mut self, class: Value, value: Value) -> Done<Value> {
        if let Value::Object(object) = value
            && let Kind::Promise(_) = self.heap.object(object).kind
            && self.get(value, names::CONSTRUCTOR)? == class
        {
            return Ok(value);
        }
        let capability = self.capability(class)?;
        self.call(capability.resolve, Value::Undefined, &[value])?;
        Ok(capability.promise)
    }

    fn finish_finally(&mut self, call: &Call, after: &'static Native, value: Value) -> Done<Value> {
        let (work, class) = (self.data(call, 0), self.data(call, 1));
        let result = self.call(work, Value::Undefined, &[])?;
        let promise = self.promise_by(class, result)?;
        let after = self.native(after, &[value]);
        self.invoke(promise, "then", &[Value::Object(after)])
    }

    fn count_down(&mut self, count: Value, all: Value, finish: Value, is_any: bool) -> Done<Value> {
        let Value::Cell(cell) = count else {
            return Ok(Value::Undefined);
        };
        let Value::Number(left) = self.heap.in_cell(cell) else {
            return Ok(Value::Undefined);
        };
        self.heap.set_cell(cell, Value::Number(left - 1.0));
        if left > 1.0 {
            return Ok(Value::Undefined);
        }
        let mut value = all;
        if let Value::Object(all) = all {
            let values = self.heap.object(all).elements.clone();
            value = self.array(values);
        }
        if is_any {
            let prototype = self.known(Known::AggregateError);
            let text = self.heap.str("All promises were rejected");
            let error = self.error_from(prototype, Some(text));
            self.define_value(error, names::ERRORS, value, Flags::HIDDEN)?;
            value = Value::Object(error);
        }
        self.call(finish, Value::Undefined, &[value])
    }

    fn gather(&mut self, call: &Call, wanted: Wanted) -> Done<Value> {
        let capability = self.capability(call.this)?;
        match self.gather_all(call, wanted, capability) {
            Ok(()) => {}
            Err(Thrown::Value(error)) => {
                self.call(capability.reject, Value::Undefined, &[error])?;
            }
            Err(thrown) => return Err(thrown),
        }
        Ok(capability.promise)
    }

    fn gather_all(&mut self, call: &Call, wanted: Wanted, capability: Capability) -> Done<()> {
        let resolve = self.get(call.this, names::RESOLVE)?;
        self.callable(resolve)?;
        let values = self.argument(call, 0);
        let (iterator, next) = self.iterator_of(values)?;
        let all = self.array(Vec::new());
        let count = Value::Cell(self.heap.cell(Value::Number(1.0)));
        let is_any = wanted == Wanted::Any;
        let finish = if is_any {
            capability.reject
        } else {
            capability.resolve
        };
        let mut place = 0.0;
        self.each_of(iterator, next, &mut |engine, value| {
            if let Value::Object(all) = all {
                engine.append(all, Value::Undefined);
            }
            let promise = engine.call(resolve, call.this, &[value])?;
            let (mut kept, mut broken) = (capability.resolve, capability.reject);
            if wanted != Wanted::Race {
                let used = Value::Cell(engine.heap.cell(Value::Bool(false)));
                let mut collect = |status| {
                    let data = [
                        used,
                        all,
                        Value::Number(place),
                        count,
                        finish,
                        status,
                        Value::Bool(is_any),
                    ];
                    Value::Object(engine.native(&COLLECT, &data))
                };
                match wanted {
                    Wanted::All => kept = collect(Value::Undefined),
                    Wanted::Any => broken = collect(Value::Undefined),
                    _ => {
                        kept = collect(Value::Bool(true));
                        broken = collect(Value::Bool(false));
                    }
                }
                if let Value::Cell(cell) = count
                    && let Value::Number(left) = engine.heap.in_cell(cell)
                {
                    engine.heap.set_cell(cell, Value::Number(left + 1.0));
                }
            }
            place += 1.0;
            engine.invoke(promise, "then", &[kept, broken])?;
            Ok(true)
        })?;
        if wanted != Wanted::Race {
            self.count_down(count, all, finish, is_any)?;
        }
        Ok(())
    }
}
