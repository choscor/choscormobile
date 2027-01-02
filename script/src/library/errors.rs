use super::{class, method};
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Known, Native};
use crate::shape::Flags;
use alloc::vec::Vec;

macro_rules! errors {
    ($($place:ident $name:literal $known:ident,)*) => {
        $(
            static $place: Native = class($name, 1, |engine, call| {
                engine.new_error(call, Known::$known, 0)
            });
        )*

        const KINDS: &[(&Native, Known)] = &[$((&$place, Known::$known),)*];
    };
}

static ERROR: Native = class("Error", 1, |engine, call| {
    engine.new_error(call, Known::Error, 0)
});

errors! {
    TYPE "TypeError" TypeError,
    RANGE "RangeError" RangeError,
    SYNTAX "SyntaxError" SyntaxError,
    REFERENCE "ReferenceError" ReferenceError,
    EVAL "EvalError" EvalError,
    ADDRESS "URIError" AddressError,
}

static AGGREGATE: Native = class("AggregateError", 2, |engine, call| {
    let error = engine.new_error(call, Known::AggregateError, 1)?;
    let values = engine.argument(call, 0);
    let all = engine.array(Vec::new());
    engine.each(values, |engine, value| {
        if let Value::Object(all) = all {
            engine.append(all, value);
        }
        Ok(true)
    })?;
    if let Value::Object(error) = error {
        engine.define_value(error, names::ERRORS, all, Flags::HIDDEN)?;
    }
    Ok(error)
});

static STATICS: &[Native] = &[
    method("captureStackTrace", 2, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.object_argument(object)?;
        let prototype = engine.known(Known::Error);
        let error = engine.error_from(prototype, None);
        let stack = engine.get(Value::Object(error), names::STACK)?;
        engine.define_value(object, names::STACK, stack, Flags::HIDDEN)?;
        Ok(Value::Undefined)
    }),
    method("isError", 1, |engine, call| {
        let is_error = match engine.argument(call, 0) {
            Value::Object(object) => matches!(engine.heap.object(object).kind, Kind::Error),
            _ => false,
        };
        Ok(Value::Bool(is_error))
    }),
];

static METHODS: &[Native] = &[method("toString", 0, |engine, call| {
    engine.object_argument(call.this)?;
    let mut parts = Vec::new();
    for (name, other) in [(names::NAME, "Error"), (names::MESSAGE, "")] {
        let value = engine.get(call.this, name)?;
        parts.push(if value == Value::Undefined {
            crate::letters::Letters::of(other)
        } else {
            engine.letters(value)?
        });
    }
    let (name, message) = (&parts[0], &parts[1]);
    let text = if name.is_empty() {
        message.clone()
    } else if message.is_empty() {
        name.clone()
    } else {
        let between = crate::letters::Letters::of(": ");
        name.joined(&between).joined(message)
    };
    Ok(engine.heap.text(text))
})];

pub fn prepare(engine: &mut Engine) {
    let base = engine.add_global_class(&ERROR, Known::Error, STATICS, METHODS);
    let prototype = engine.known(Known::Error);
    name_error(engine, prototype, "Error");
    for (native, known) in KINDS
        .iter()
        .copied()
        .chain([(&AGGREGATE, Known::AggregateError)])
    {
        let prototype = engine.fresh_prototype(known, Known::Error);
        let class = engine.add_class(native, prototype, &[], &[]);
        engine.set_prototype(class, Some(base)).ok();
        name_error(engine, prototype, native.name);
        engine.add_global(native.name, Value::Object(class));
    }
}

fn name_error(engine: &mut Engine, prototype: ObjectRef, name: &str) {
    let name = engine.heap.str(name);
    let empty = engine.heap.str("");
    let hidden = Flags::HIDDEN;
    engine.heap.add_slot(prototype, names::NAME, name, hidden);
    engine
        .heap
        .add_slot(prototype, names::MESSAGE, empty, hidden);
}

impl Engine {
    fn new_error(&mut self, call: &Call, known: Known, first: usize) -> Done<Value> {
        let class = call.new_target.unwrap_or(call.function);
        let prototype = self.prototype_of(class, known)?;
        let message = self.argument(call, first);
        let message = if message == Value::Undefined {
            None
        } else {
            Some(Value::Text(self.to_text(message)?))
        };
        let error = self.error_from(prototype, message);
        if let Value::Object(options) = self.argument(call, first + 1)
            && self.has(options, names::CAUSE)?
        {
            let cause = self.get(Value::Object(options), names::CAUSE)?;
            self.define_value(error, names::CAUSE, cause, Flags::HIDDEN)?;
        }
        Ok(Value::Object(error))
    }
}
