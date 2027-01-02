use super::{class, method};
use crate::atoms::Atom;
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Found, Known, Native, Own};
use crate::shape::Flags;
use alloc::format;
use alloc::vec::Vec;

static OBJECT: Native = class("Object", 1, |engine, call| {
    if let Some(new_target) = call.new_target
        && new_target != call.function
    {
        let prototype = engine.prototype_of(new_target, Known::Object)?;
        return Ok(Value::Object(
            engine.heap.plain(Some(prototype), Kind::Plain),
        ));
    }
    let value = engine.argument(call, 0);
    if value.is_nothing() {
        return Ok(Value::Object(engine.new_object()));
    }
    engine.to_object(value).map(Value::Object)
});

static STATICS: &[Native] = &[
    method("assign", 2, |engine, call| {
        let target = engine.argument(call, 0);
        let target = engine.to_object(target)?;
        for source in engine.arguments(call, 1) {
            if source.is_nothing() {
                continue;
            }
            let source = engine.to_object(source)?;
            for name in engine.own_keys(source)? {
                let Some(own) = engine.own(source, name)? else {
                    continue;
                };
                if own.flags.has(Flags::LISTED) {
                    let value = engine.get(Value::Object(source), name)?;
                    engine.set(Value::Object(target), name, value)?;
                }
            }
        }
        Ok(Value::Object(target))
    }),
    method("create", 2, |engine, call| {
        let parent = engine.argument(call, 0);
        let parent = engine.parent_from(parent)?;
        let object = engine.heap.plain(parent, Kind::Plain);
        let about = engine.argument(call, 1);
        if about != Value::Undefined {
            engine.define_all(object, about)?;
        }
        Ok(Value::Object(object))
    }),
    method("defineProperties", 2, |engine, call| {
        let target = engine.argument(call, 0);
        let object = engine.object_argument(target)?;
        let about = engine.argument(call, 1);
        engine.define_all(object, about)?;
        Ok(target)
    }),
    method("defineProperty", 3, |engine, call| {
        let target = engine.argument(call, 0);
        let object = engine.object_argument(target)?;
        let name = engine.argument(call, 1);
        let name = engine.to_key(name)?;
        let about = engine.argument(call, 2);
        let found = engine.to_found(about)?;
        if !engine.define(object, name, &found)? {
            return Err(engine.cannot_define(name));
        }
        Ok(target)
    }),
    method("entries", 1, |engine, call| {
        engine.listed(call, |engine, key, value| {
            let key = engine.key_value(key);
            engine.array(Vec::from([key, value]))
        })
    }),
    method("freeze", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.settle(value, true)
    }),
    method("fromEntries", 1, |engine, call| {
        let object = engine.new_object();
        let values = engine.argument(call, 0);
        engine.each(values, |engine, pair| {
            engine.object_argument(pair)?;
            let key = engine.item(pair, Value::Number(0.0))?;
            let value = engine.item(pair, Value::Number(1.0))?;
            let key = engine.to_key(key)?;
            engine.define_or_throw(object, key, value, Flags::ALL)?;
            Ok(true)
        })?;
        Ok(Value::Object(object))
    }),
    method("getOwnPropertyDescriptor", 2, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.to_object(object)?;
        let name = engine.argument(call, 1);
        let name = engine.to_key(name)?;
        let own = engine.own(object, name)?;
        Ok(engine.from_own(own))
    }),
    method("getOwnPropertyDescriptors", 1, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.to_object(object)?;
        let result = engine.new_object();
        for name in engine.own_keys(object)? {
            let own = engine.own(object, name)?;
            if own.is_some() {
                let about = engine.from_own(own);
                engine.define_value(result, name, about, Flags::ALL)?;
            }
        }
        Ok(Value::Object(result))
    }),
    method("getOwnPropertyNames", 1, |engine, call| {
        engine.names_list(call, false)
    }),
    method("getOwnPropertySymbols", 1, |engine, call| {
        engine.names_list(call, true)
    }),
    method("getPrototypeOf", 1, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.to_object(object)?;
        let parent = engine.prototype(object)?;
        Ok(parent.map_or(Value::Null, Value::Object))
    }),
    method("groupBy", 2, |engine, call| {
        let (values, work) = (engine.argument(call, 0), engine.argument(call, 1));
        engine.callable(work)?;
        let result = engine.heap.plain(None, Kind::Plain);
        let mut place = 0.0;
        engine.each(values, |engine, value| {
            let key = engine.call(work, Value::Undefined, &[value, Value::Number(place)])?;
            place += 1.0;
            let key = engine.to_key(key)?;
            if let Some(Value::Object(group)) = engine.own(result, key)?.map(|own| own.value) {
                engine.append(group, value);
            } else {
                let group = engine.array(Vec::from([value]));
                engine.define_value(result, key, group, Flags::ALL)?;
            }
            Ok(true)
        })?;
        Ok(Value::Object(result))
    }),
    method("hasOwn", 2, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.to_object(object)?;
        let name = engine.argument(call, 1);
        let name = engine.to_key(name)?;
        Ok(Value::Bool(engine.own(object, name)?.is_some()))
    }),
    method("is", 2, |engine, call| {
        let (one, two) = (engine.argument(call, 0), engine.argument(call, 1));
        Ok(Value::Bool(engine.is_same_value(one, two)))
    }),
    method("isExtensible", 1, |engine, call| {
        match engine.argument(call, 0) {
            Value::Object(object) => engine.is_open(object).map(Value::Bool),
            _ => Ok(Value::Bool(false)),
        }
    }),
    method("isFrozen", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.is_settled(value, true)
    }),
    method("isSealed", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.is_settled(value, false)
    }),
    method("keys", 1, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.to_object(object)?;
        let keys = engine.listed_keys(object)?;
        let keys = keys.into_iter().map(|key| engine.key_value(key)).collect();
        Ok(engine.array(keys))
    }),
    method("preventExtensions", 1, |engine, call| {
        let value = engine.argument(call, 0);
        if let Value::Object(object) = value
            && !engine.close_object(object)?
        {
            return Err(engine.wrong("Cannot prevent extensions"));
        }
        Ok(value)
    }),
    method("seal", 1, |engine, call| {
        let value = engine.argument(call, 0);
        engine.settle(value, false)
    }),
    method("setPrototypeOf", 2, |engine, call| {
        let (value, parent) = (engine.argument(call, 0), engine.argument(call, 1));
        if value.is_nothing() {
            return Err(engine.wrong("Object.setPrototypeOf called on null or undefined"));
        }
        let parent = engine.parent_from(parent)?;
        if let Value::Object(object) = value
            && !engine.set_prototype(object, parent)?
        {
            return Err(engine.wrong("Cannot set prototype"));
        }
        Ok(value)
    }),
    method("values", 1, |engine, call| {
        engine.listed(call, |_, _, value| value)
    }),
];

static METHODS: &[Native] = &[
    method("hasOwnProperty", 1, |engine, call| {
        let name = engine.argument(call, 0);
        let name = engine.to_key(name)?;
        let object = engine.to_object(call.this)?;
        Ok(Value::Bool(engine.own(object, name)?.is_some()))
    }),
    method("isPrototypeOf", 1, |engine, call| {
        let Value::Object(mut object) = engine.argument(call, 0) else {
            return Ok(Value::Bool(false));
        };
        let own = engine.to_object(call.this)?;
        while let Some(parent) = engine.prototype(object)? {
            if parent == own {
                return Ok(Value::Bool(true));
            }
            object = parent;
            engine.count_step()?;
        }
        Ok(Value::Bool(false))
    }),
    method("propertyIsEnumerable", 1, |engine, call| {
        let name = engine.argument(call, 0);
        let name = engine.to_key(name)?;
        let object = engine.to_object(call.this)?;
        let own = engine.own(object, name)?;
        Ok(Value::Bool(
            own.is_some_and(|own| own.flags.has(Flags::LISTED)),
        ))
    }),
    method("toLocaleString", 0, |engine, call| {
        engine.invoke(call.this, "toString", &[])
    }),
    method("toString", 0, |engine, call| engine.tag_text(call.this)),
    method("valueOf", 0, |engine, call| {
        engine.to_object(call.this).map(Value::Object)
    }),
    method("get __proto__", 0, |engine, call| {
        let object = engine.to_object(call.this)?;
        let parent = engine.prototype(object)?;
        Ok(parent.map_or(Value::Null, Value::Object))
    }),
    method("set __proto__", 1, |engine, call| {
        if call.this.is_nothing() {
            return Err(engine.wrong("Object.prototype.__proto__ called on null or undefined"));
        }
        let parent = match engine.argument(call, 0) {
            Value::Object(parent) => Some(parent),
            Value::Null => None,
            _ => return Ok(Value::Undefined),
        };
        if let Value::Object(object) = call.this
            && !engine.set_prototype(object, parent)?
        {
            return Err(engine.wrong("Cannot set prototype"));
        }
        Ok(Value::Undefined)
    }),
    method("__defineGetter__", 2, |engine, call| {
        engine.old_accessor(call, true)
    }),
    method("__defineSetter__", 2, |engine, call| {
        engine.old_accessor(call, false)
    }),
    method("__lookupGetter__", 1, |engine, call| {
        engine.old_lookup(call, |own| own.get)
    }),
    method("__lookupSetter__", 1, |engine, call| {
        engine.old_lookup(call, |own| own.set)
    }),
];

pub fn prepare(engine: &mut Engine) {
    let prototype = engine.heap.plain(None, Kind::Plain);
    engine.set_known(Known::Object, prototype);
    let nothing = method_nothing();
    let function = engine.heap.plain(Some(prototype), nothing);
    engine.heap.object_mut(function).is_lazy = true;
    engine.set_known(Known::Function, function);
    let global = engine.heap.plain(Some(prototype), Kind::Plain);
    engine.global = global;
    let class = engine.add_class(&OBJECT, prototype, STATICS, METHODS);
    engine.add_global("Object", Value::Object(class));
}

fn method_nothing() -> Kind {
    static NOTHING: Native = method("", 0, |_, _| Ok(Value::Undefined));
    Kind::Native(&NOTHING, [].into())
}

impl Engine {
    pub fn parent_from(&mut self, value: Value) -> Done<Option<ObjectRef>> {
        match value {
            Value::Object(object) => Ok(Some(object)),
            Value::Null => Ok(None),
            _ => Err(self.wrong("Object prototype may only be an Object or null")),
        }
    }

    pub fn listed_keys(&mut self, object: ObjectRef) -> Done<Vec<Atom>> {
        let mut keys = self.own_keys(object)?;
        let mut kept = 0;
        for place in 0..keys.len() {
            let key = keys[place];
            if self.heap.atoms.is_symbol(key) {
                continue;
            }
            let own = self.own(object, key)?;
            if own.is_some_and(|own| own.flags.has(Flags::LISTED)) {
                keys[kept] = key;
                kept += 1;
            }
        }
        keys.truncate(kept);
        Ok(keys)
    }

    fn listed(&mut self, call: &Call, make: fn(&mut Self, Atom, Value) -> Value) -> Done<Value> {
        let object = self.argument(call, 0);
        let object = self.to_object(object)?;
        let result = self.array(Vec::new());
        let Value::Object(array) = result else {
            return Ok(result);
        };
        for key in self.own_keys(object)? {
            if self.heap.atoms.is_symbol(key) {
                continue;
            }
            let own = self.own(object, key)?;
            if own.is_some_and(|own| own.flags.has(Flags::LISTED)) {
                let value = self.get(Value::Object(object), key)?;
                let value = make(self, key, value);
                self.append(array, value);
            }
        }
        Ok(result)
    }

    fn names_list(&mut self, call: &Call, is_symbols: bool) -> Done<Value> {
        let object = self.argument(call, 0);
        let object = self.to_object(object)?;
        let mut all = Vec::new();
        for key in self.own_keys(object)? {
            if self.heap.atoms.is_symbol(key) == is_symbols {
                all.push(self.key_value(key));
            }
        }
        Ok(self.array(all))
    }

    pub fn to_found(&mut self, about: Value) -> Done<Found> {
        let object = self.object_argument(about)?;
        let mut all = [None; 6];
        let fields = [
            names::ENUMERABLE,
            names::CONFIGURABLE,
            names::VALUE,
            names::WRITABLE,
            names::GET,
            names::SET,
        ];
        for (slot, name) in all.iter_mut().zip(fields) {
            if self.has(object, name)? {
                *slot = Some(self.get(about, name)?);
            }
        }
        let [is_listed, is_open, value, is_writable, get, set] = all;
        for part in [get, set].into_iter().flatten() {
            if part != Value::Undefined {
                self.callable(part)?;
            }
        }
        if (get.is_some() || set.is_some()) && (value.is_some() || is_writable.is_some()) {
            let text = "Invalid property descriptor. Cannot both specify accessors and a value";
            return Err(self.wrong(text));
        }
        let is_on = |value: Option<Value>| value.map(|value| self.is_true(value));
        Ok(Found {
            value,
            get,
            set,
            is_writable: is_on(is_writable),
            is_listed: is_on(is_listed),
            is_open: is_on(is_open),
        })
    }

    pub fn from_found(&mut self, found: &Found) -> Value {
        let object = self.new_object();
        let fields = [
            (names::VALUE, found.value),
            (names::WRITABLE, found.is_writable.map(Value::Bool)),
            (names::GET, found.get),
            (names::SET, found.set),
            (names::ENUMERABLE, found.is_listed.map(Value::Bool)),
            (names::CONFIGURABLE, found.is_open.map(Value::Bool)),
        ];
        for (name, value) in fields {
            if let Some(value) = value {
                self.heap.add_slot(object, name, value, Flags::ALL);
            }
        }
        Value::Object(object)
    }

    pub fn from_own(&mut self, own: Option<Own>) -> Value {
        own.map_or(Value::Undefined, |own| self.from_found(&own.found()))
    }

    fn define_all(&mut self, object: ObjectRef, about: Value) -> Done<()> {
        let about = self.to_object(about)?;
        let mut all = Vec::new();
        for name in self.own_keys(about)? {
            let own = self.own(about, name)?;
            if own.is_some_and(|own| own.flags.has(Flags::LISTED)) {
                let one = self.get(Value::Object(about), name)?;
                let found = self.to_found(one)?;
                let values = [found.value, found.get, found.set];
                self.heap.kept.extend(values.into_iter().flatten());
                all.push((name, found));
            }
        }
        for (name, found) in all {
            if !self.define(object, name, &found)? {
                return Err(self.cannot_define(name));
            }
        }
        Ok(())
    }

    pub fn freeze(&mut self, object: ObjectRef) -> Done<Value> {
        self.settle(Value::Object(object), true)
    }

    fn settle(&mut self, value: Value, is_frozen: bool) -> Done<Value> {
        let Value::Object(object) = value else {
            return Ok(value);
        };
        if !self.close_object(object)? {
            return Err(self.wrong("Cannot prevent extensions"));
        }
        for name in self.own_keys(object)? {
            let mut found = Found {
                is_open: Some(false),
                ..Found::default()
            };
            if is_frozen {
                let Some(own) = self.own(object, name)? else {
                    continue;
                };
                if !own.is_accessor() {
                    found.is_writable = Some(false);
                }
            }
            if !self.define(object, name, &found)? {
                return Err(self.cannot_define(name));
            }
        }
        Ok(value)
    }

    fn is_settled(&mut self, value: Value, is_frozen: bool) -> Done<Value> {
        let Value::Object(object) = value else {
            return Ok(Value::Bool(true));
        };
        if self.is_open(object)? {
            return Ok(Value::Bool(false));
        }
        for name in self.own_keys(object)? {
            let Some(own) = self.own(object, name)? else {
                continue;
            };
            let is_writable = !own.is_accessor() && own.flags.has(Flags::WRITABLE);
            if own.flags.has(Flags::OPEN) || is_frozen && is_writable {
                return Ok(Value::Bool(false));
            }
        }
        Ok(Value::Bool(true))
    }

    pub fn tag_text(&mut self, value: Value) -> Done<Value> {
        let tag = match value {
            Value::Undefined => "Undefined",
            Value::Null => "Null",
            _ => {
                let object = self.to_object(value)?;
                let other = if self.is_array(Value::Object(object))? {
                    "Array"
                } else {
                    match &self.heap.object(object).kind {
                        Kind::Arguments => "Arguments",
                        Kind::Error => "Error",
                        Kind::Bool(_) => "Boolean",
                        Kind::Number(_) => "Number",
                        Kind::Text(_) => "String",
                        Kind::Date(_) => "Date",
                        Kind::Pattern(_) => "RegExp",
                        _ if self.is_callable(Value::Object(object)) => "Function",
                        _ => "Object",
                    }
                };
                let tag = self.get(Value::Object(object), names::TO_STRING_TAG)?;
                if let Value::Text(tag) = tag {
                    let tag = self.heap.letters(tag);
                    let mut text = crate::letters::Builder::default();
                    text.push_str("[object ");
                    text.push(&tag);
                    text.push_str("]");
                    return Ok(self.heap.text(text.finish()));
                }
                other
            }
        };
        Ok(self.heap.str(&format!("[object {tag}]")))
    }

    fn old_accessor(&mut self, call: &Call, is_getter: bool) -> Done<Value> {
        let object = self.to_object(call.this)?;
        let work = self.argument(call, 1);
        self.callable(work)?;
        let name = self.argument(call, 0);
        let name = self.to_key(name)?;
        let (get, set) = if is_getter {
            (Some(work), None)
        } else {
            (None, Some(work))
        };
        let flags = Flags::LISTED.and(Flags::OPEN);
        self.define_accessor(object, name, get, set, flags)?;
        Ok(Value::Undefined)
    }

    fn old_lookup(&mut self, call: &Call, part: fn(&Own) -> Value) -> Done<Value> {
        let object = self.to_object(call.this)?;
        let name = self.argument(call, 0);
        let name = self.to_key(name)?;
        let mut next = Some(object);
        while let Some(object) = next {
            if let Some(own) = self.own(object, name)? {
                return Ok(if own.is_accessor() {
                    part(&own)
                } else {
                    Value::Undefined
                });
            }
            next = self.prototype(object)?;
            self.count_step()?;
        }
        Ok(Value::Undefined)
    }
}
