use super::{class, method};
use crate::heap::Value;
use crate::names;
use crate::object::{Bound, Kind};
use crate::run::{Call, Done, Engine, Found, Known, Native};
use crate::shape::Flags;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

static FUNCTION: Native = class("Function", 1, |engine, call| {
    engine.function_by(call, "function", Known::Function)
});

static GENERATOR: Native = class("GeneratorFunction", 1, |engine, call| {
    engine.function_by(call, "function*", Known::GeneratorFunction)
});

static ASYNC: Native = class("AsyncFunction", 1, |engine, call| {
    engine.function_by(call, "async function", Known::AsyncFunction)
});

static ASYNC_GENERATOR: Native = class("AsyncGeneratorFunction", 1, |engine, call| {
    engine.function_by(call, "async function*", Known::AsyncGeneratorFunction)
});

static THROWER: Native = method("", 0, |engine, _| {
    let text = "'caller', 'callee', and 'arguments' properties may not be accessed";
    Err(engine.wrong(text))
});

static METHODS: &[Native] = &[
    method("apply", 2, |engine, call| {
        engine.callable(call.this)?;
        let this = engine.argument(call, 0);
        let values = engine.argument(call, 1);
        let values = if values.is_nothing() {
            Vec::new()
        } else {
            engine.list_from(values)?
        };
        engine.call(call.this, this, &values)
    }),
    method("bind", 1, |engine, call| {
        engine.callable(call.this)?;
        let Value::Object(target) = call.this else {
            return Ok(Value::Undefined);
        };
        let this = engine.argument(call, 0);
        let values = engine.arguments(call, 1);
        let count = crate::numbers::from_usize(values.len());
        let parent = engine.prototype(target)?;
        let bound = Bound {
            target,
            this,
            values,
        };
        let bound = engine.heap.plain(parent, Kind::Bound(Box::new(bound)));
        let mut length = 0.0;
        if engine.own(target, names::LENGTH)?.is_some()
            && let Value::Number(known) = engine.get(call.this, names::LENGTH)?
        {
            length = (crate::numbers::to_whole(known) - count).max(0.0);
        }
        let length = Value::Number(length);
        engine
            .heap
            .add_slot(bound, names::LENGTH, length, Flags::OPEN);
        let name = match engine.get(call.this, names::NAME)? {
            Value::Text(name) => engine.heap.letters(name),
            _ => crate::letters::Letters::of(""),
        };
        let name = crate::letters::Letters::of("bound ").joined(&name);
        let name = engine.heap.text(name);
        engine.heap.add_slot(bound, names::NAME, name, Flags::OPEN);
        Ok(Value::Object(bound))
    }),
    method("call", 1, |engine, call| {
        engine.callable(call.this)?;
        let this = engine.argument(call, 0);
        let values = engine.arguments(call, 1);
        engine.call(call.this, this, &values)
    }),
    method("toString", 0, |engine, call| {
        let text = match call.this {
            Value::Object(object) => match &engine.heap.object(object).kind {
                Kind::Function(closure) => Some(closure.code.source_text()),
                Kind::Native(native, _) => Some(alloc::format!(
                    "function {}() {{ [native code] }}",
                    native.name
                )),
                _ if engine.is_callable(call.this) => {
                    Some(String::from("function () { [native code] }"))
                }
                _ => None,
            },
            _ => None,
        };
        match text {
            Some(text) => Ok(engine.heap.str(&text)),
            None => Err(engine.wrong("Function.prototype.toString requires a function")),
        }
    }),
    method("[Symbol.hasInstance]", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.is_plain_instance(value, call.this).map(Value::Bool)
    }),
];

pub fn prepare(engine: &mut Engine) {
    let prototype = engine.known(Known::Function);
    engine.own(prototype, names::NAME).ok();
    let function = engine.add_class(&FUNCTION, prototype, &[], METHODS);
    engine.add_global("Function", Value::Object(function));
    let thrower = engine.native(&THROWER, &[]);
    let length = names::LENGTH;
    for name in [length, names::NAME] {
        let fixed = Found {
            is_open: Some(false),
            ..Found::default()
        };
        engine.define(thrower, name, &fixed).ok();
    }
    engine.close_object(thrower).ok();
    engine.set_known(Known::ThrowTypeError, thrower);
    let thrower = Value::Object(thrower);
    for name in [names::CALLER, names::ARGUMENTS] {
        let pair = engine.accessor(thrower, thrower);
        let flags = Flags::OPEN.and(Flags::ACCESSOR);
        engine.heap.add_slot(prototype, name, pair, flags);
    }
    let kinds = [
        (&GENERATOR, Known::GeneratorFunction),
        (&ASYNC, Known::AsyncFunction),
        (&ASYNC_GENERATOR, Known::AsyncGeneratorFunction),
    ];
    for (native, known) in kinds {
        let own = engine.fresh_prototype(known, Known::Function);
        let class = engine.native(native, &[]);
        engine.set_prototype(class, Some(function)).ok();
        let value = Value::Object(own);
        engine.own(class, names::NAME).ok();
        engine
            .heap
            .add_slot(class, names::PROTOTYPE, value, Flags::NONE);
        let class = Value::Object(class);
        engine
            .heap
            .add_slot(own, names::CONSTRUCTOR, class, Flags::OPEN);
        engine.add_tag(own, native.name);
    }
}

impl Engine {
    fn function_by(&mut self, call: &Call, start: &str, known: Known) -> Done<Value> {
        let mut parts = Vec::new();
        for value in self.arguments(call, 0) {
            parts.push(self.letters(value)?.text());
        }
        let body = parts.pop().unwrap_or_default();
        let parameters = parts.join(",");
        let name = self.caller_name();
        let value = self.new_function(start, &name, &parameters, &body)?;
        if let (Value::Object(function), Some(new_target)) = (value, call.new_target)
            && new_target != call.function
        {
            let prototype = self.prototype_of(new_target, known)?;
            self.set_prototype(function, Some(prototype))?;
        }
        Ok(value)
    }

    pub fn list_from(&mut self, value: Value) -> Done<Vec<Value>> {
        let Value::Object(object) = value else {
            return Err(self.wrong("CreateListFromArrayLike called on non-object"));
        };
        let length = self.length_of(object)?;
        if length > 300_000.0 {
            return Err(self.out_of_range("Too many arguments"));
        }
        let length = crate::numbers::to_usize(length);
        let mut all = Vec::with_capacity(length);
        for place in 0..length {
            let value = self.item(value, Value::Number(crate::numbers::from_usize(place)))?;
            self.keep(&[value]);
            all.push(value);
        }
        Ok(all)
    }
}
