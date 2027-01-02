use super::{class, method};
use crate::atoms::Atom;
use crate::heap::Value;
use crate::letters::Letters;
use crate::names;
use crate::object::Kind;
use crate::run::{Done, Engine, Known, Native};
use crate::shape::Flags;

static SYMBOL: Native = class("Symbol", 0, |engine, call| {
    if call.new_target.is_some() {
        return Err(engine.wrong("Symbol is not a constructor"));
    }
    let description = engine.argument(call, 0);
    let (letters, is_named) = if description == Value::Undefined {
        (Letters::of(""), false)
    } else {
        (engine.letters(description)?, true)
    };
    let symbol = engine.heap.atoms.symbol(letters, false);
    if !is_named {
        engine.heap.atoms.unname(symbol);
    }
    Ok(Value::Symbol(symbol))
});

static STATICS: &[Native] = &[
    method("for", 1, |engine, call| {
        let name = engine.argument(call, 0);
        let name = engine.letters(name)?;
        Ok(Value::Symbol(engine.symbol_for(&name)))
    }),
    method("keyFor", 1, |engine, call| {
        let Value::Symbol(symbol) = engine.argument(call, 0) else {
            return Err(engine.wrong("Symbol.keyFor requires a symbol"));
        };
        let name = engine.shared_name(symbol);
        Ok(name.map_or(Value::Undefined, |name| engine.heap.text(name)))
    }),
];

static METHODS: &[Native] = &[
    method("toString", 0, |engine, call| {
        let symbol = engine.this_symbol(call.this)?;
        let name = engine.heap.atoms.letters(symbol).text();
        Ok(engine.heap.str(&alloc::format!("Symbol({name})")))
    }),
    method("valueOf", 0, |engine, call| {
        engine.this_symbol(call.this).map(Value::Symbol)
    }),
    method("get description", 0, |engine, call| {
        let symbol = engine.this_symbol(call.this)?;
        if engine.heap.atoms.is_unnamed(symbol) {
            return Ok(Value::Undefined);
        }
        let name = engine.heap.atoms.letters(symbol);
        Ok(engine.heap.text(name))
    }),
    method("[Symbol.toPrimitive]", 1, |engine, call| {
        engine.this_symbol(call.this).map(Value::Symbol)
    }),
];

pub fn prepare(engine: &mut Engine) {
    let class = engine.add_global_class(&SYMBOL, Known::Symbol, STATICS, METHODS);
    engine.add_tag(engine.known(Known::Symbol), "Symbol");
    for (name, atom) in names::well_known() {
        engine.add_value(class, name, Value::Symbol(atom), Flags::NONE);
    }
}

impl Engine {
    fn this_symbol(&mut self, value: Value) -> Done<Atom> {
        match value {
            Value::Symbol(symbol) => return Ok(symbol),
            Value::Object(object) => {
                if let Kind::Symbol(symbol) = self.heap.object(object).kind {
                    return Ok(symbol);
                }
            }
            _ => {}
        }
        Err(self.wrong("This is not a symbol"))
    }
}
