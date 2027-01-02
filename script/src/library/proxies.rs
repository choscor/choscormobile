use super::{class, method};
use crate::atoms::Atom;
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Found, Native, Own};
use crate::shape::Flags;
use alloc::boxed::Box;
use alloc::vec::Vec;

static PROXY: Native = class("Proxy", 2, |engine, call| {
    engine.only_new(call)?;
    engine.new_proxy(call)
});

static STATICS: &[Native] = &[method("revocable", 2, |engine, call| {
    let proxy = engine.new_proxy(call)?;
    let revoke = Value::Object(engine.native(&REVOKE, &[proxy]));
    let result = engine.new_object();
    engine
        .heap
        .add_slot(result, names::PROXY, proxy, Flags::ALL);
    engine
        .heap
        .add_slot(result, names::REVOKE, revoke, Flags::ALL);
    Ok(Value::Object(result))
})];

static REVOKE: Native = method("", 0, |engine, call| {
    if let Value::Object(proxy) = engine.data(call, 0)
        && let Kind::Proxy(pair) = &mut engine.heap.object_mut(proxy).kind
    {
        pair.0 = None;
    }
    Ok(Value::Undefined)
});

static REFLECT: &[Native] = &[
    method("apply", 3, |engine, call| {
        let (function, this) = (engine.argument(call, 0), engine.argument(call, 1));
        engine.callable(function)?;
        let values = engine.argument(call, 2);
        let values = engine.list_from(values)?;
        engine.call(function, this, &values)
    }),
    method("construct", 2, |engine, call| {
        let target = engine.argument(call, 0);
        let new_target = if call.count > 2 {
            engine.argument(call, 2)
        } else {
            target
        };
        for class in [target, new_target] {
            if !engine.is_constructor(class) {
                return Err(engine.not_a_constructor(class));
            }
        }
        let values = engine.argument(call, 1);
        let values = engine.list_from(values)?;
        let target = engine.object_argument(target)?;
        let new_target = engine.object_argument(new_target)?;
        engine.construct(target, new_target, &values)
    }),
    method("defineProperty", 3, |engine, call| {
        let (object, name) = engine.object_and_name(call)?;
        let about = engine.argument(call, 2);
        let found = engine.to_found(about)?;
        engine.define(object, name, &found).map(Value::Bool)
    }),
    method("deleteProperty", 2, |engine, call| {
        let (object, name) = engine.object_and_name(call)?;
        engine.delete(object, name).map(Value::Bool)
    }),
    method("get", 2, |engine, call| {
        let (object, name) = engine.object_and_name(call)?;
        let receiver = if call.count > 2 {
            engine.argument(call, 2)
        } else {
            Value::Object(object)
        };
        engine.get_for(object, name, receiver)
    }),
    method("getOwnPropertyDescriptor", 2, |engine, call| {
        let (object, name) = engine.object_and_name(call)?;
        let own = engine.own(object, name)?;
        Ok(engine.from_own(own))
    }),
    method("getPrototypeOf", 1, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.object_argument(object)?;
        let parent = engine.prototype(object)?;
        Ok(parent.map_or(Value::Null, Value::Object))
    }),
    method("has", 2, |engine, call| {
        let (object, name) = engine.object_and_name(call)?;
        engine.has(object, name).map(Value::Bool)
    }),
    method("isExtensible", 1, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.object_argument(object)?;
        engine.is_open(object).map(Value::Bool)
    }),
    method("ownKeys", 1, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.object_argument(object)?;
        let keys = engine.own_keys(object)?;
        let keys = keys.into_iter().map(|key| engine.key_value(key)).collect();
        Ok(engine.array(keys))
    }),
    method("preventExtensions", 1, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.object_argument(object)?;
        engine.close_object(object).map(Value::Bool)
    }),
    method("set", 3, |engine, call| {
        let (object, name) = engine.object_and_name(call)?;
        let value = engine.argument(call, 2);
        let receiver = if call.count > 3 {
            engine.argument(call, 3)
        } else {
            Value::Object(object)
        };
        engine
            .set_for(object, name, value, receiver)
            .map(Value::Bool)
    }),
    method("setPrototypeOf", 2, |engine, call| {
        let object = engine.argument(call, 0);
        let object = engine.object_argument(object)?;
        let parent = engine.argument(call, 1);
        let parent = engine.parent_from(parent)?;
        engine.set_prototype(object, parent).map(Value::Bool)
    }),
];

pub fn prepare(engine: &mut Engine) {
    let class = engine.native(&PROXY, &[]);
    engine.add_methods(class, STATICS);
    engine.add_global("Proxy", Value::Object(class));
    let reflect = engine.new_object();
    engine.add_methods(reflect, REFLECT);
    engine.add_tag(reflect, "Reflect");
    engine.add_global("Reflect", Value::Object(reflect));
}

fn is_alike(one: Option<ObjectRef>, two: Option<ObjectRef>) -> bool {
    one == two
}

impl Engine {
    fn new_proxy(&mut self, call: &Call) -> Done<Value> {
        let (target, handler) = (self.argument(call, 0), self.argument(call, 1));
        let (Value::Object(target), Value::Object(handler)) = (target, handler) else {
            return Err(self.wrong("Cannot create proxy with a non-object as target or handler"));
        };
        let is_callable = self.is_callable(Value::Object(target));
        let pair = Box::new((Some(target), handler, is_callable));
        Ok(Value::Object(self.heap.plain(None, Kind::Proxy(pair))))
    }

    fn object_and_name(&mut self, call: &Call) -> Done<(ObjectRef, Atom)> {
        let object = self.argument(call, 0);
        let object = self.object_argument(object)?;
        let name = self.argument(call, 1);
        Ok((object, self.to_key(name)?))
    }

    fn trap(&mut self, proxy: ObjectRef, name: Atom) -> Done<(ObjectRef, Value, Option<Value>)> {
        let (target, handler) = match &self.heap.object(proxy).kind {
            Kind::Proxy(pair) => (pair.0, pair.1),
            _ => (None, proxy),
        };
        let Some(target) = target else {
            return Err(self.wrong("Cannot perform an operation on a proxy that has been revoked"));
        };
        let handler = Value::Object(handler);
        let trap = self.method_of(handler, name)?;
        Ok((target, handler, trap))
    }

    fn broken_promise(&mut self, name: &str) -> crate::run::Thrown {
        let text = alloc::format!(
            "'{name}' on proxy: the trap returned a result that breaks its target's guarantees"
        );
        self.wrong(&text)
    }

    pub(crate) fn proxy_prototype(&mut self, proxy: ObjectRef) -> Done<Option<ObjectRef>> {
        let (target, handler, trap) = self.trap(proxy, names::GET_PROTOTYPE)?;
        let Some(trap) = trap else {
            return self.prototype(target);
        };
        let parent = match self.call(trap, handler, &[Value::Object(target)])? {
            Value::Object(parent) => Some(parent),
            Value::Null => None,
            _ => return Err(self.broken_promise("getPrototypeOf")),
        };
        if !self.is_open(target)? && !is_alike(self.prototype(target)?, parent) {
            return Err(self.broken_promise("getPrototypeOf"));
        }
        Ok(parent)
    }

    pub(crate) fn proxy_set_prototype(
        &mut self,
        proxy: ObjectRef,
        parent: Option<ObjectRef>,
    ) -> Done<bool> {
        let (target, handler, trap) = self.trap(proxy, names::SET_PROTOTYPE)?;
        let Some(trap) = trap else {
            return self.set_prototype(target, parent);
        };
        let value = parent.map_or(Value::Null, Value::Object);
        let answer = self.call(trap, handler, &[Value::Object(target), value])?;
        if !self.is_true(answer) {
            return Ok(false);
        }
        if !self.is_open(target)? && !is_alike(self.prototype(target)?, parent) {
            return Err(self.broken_promise("setPrototypeOf"));
        }
        Ok(true)
    }

    pub(crate) fn proxy_is_open(&mut self, proxy: ObjectRef) -> Done<bool> {
        let (target, handler, trap) = self.trap(proxy, names::IS_EXTENSIBLE)?;
        let Some(trap) = trap else {
            return self.is_open(target);
        };
        let answer = self.call(trap, handler, &[Value::Object(target)])?;
        let answer = self.is_true(answer);
        if answer != self.is_open(target)? {
            return Err(self.broken_promise("isExtensible"));
        }
        Ok(answer)
    }

    pub(crate) fn proxy_close(&mut self, proxy: ObjectRef) -> Done<bool> {
        let (target, handler, trap) = self.trap(proxy, names::PREVENT_EXTENSIONS)?;
        let Some(trap) = trap else {
            return self.close_object(target);
        };
        let answer = self.call(trap, handler, &[Value::Object(target)])?;
        let answer = self.is_true(answer);
        if answer && self.is_open(target)? {
            return Err(self.broken_promise("preventExtensions"));
        }
        Ok(answer)
    }

    pub(crate) fn proxy_own(&mut self, proxy: ObjectRef, name: Atom) -> Done<Option<Own>> {
        let (target, handler, trap) = self.trap(proxy, names::GET_OWN)?;
        let Some(trap) = trap else {
            return self.own(target, name);
        };
        let key = self.key_value(name);
        let about = self.call(trap, handler, &[Value::Object(target), key])?;
        let known = self.own(target, name)?;
        if about == Value::Undefined {
            let Some(known) = known else {
                return Ok(None);
            };
            if !known.flags.has(Flags::OPEN) || !self.is_open(target)? {
                return Err(self.broken_promise("getOwnPropertyDescriptor"));
            }
            return Ok(None);
        }
        if !matches!(about, Value::Object(_)) {
            return Err(self.broken_promise("getOwnPropertyDescriptor"));
        }
        let is_open = self.is_open(target)?;
        let found = self.to_found(about)?;
        let found = Found {
            is_listed: Some(found.is_listed.unwrap_or(false)),
            is_open: Some(found.is_open.unwrap_or(false)),
            ..found
        };
        let found = if found.is_accessor() {
            Found {
                get: Some(found.get.unwrap_or_default()),
                set: Some(found.set.unwrap_or_default()),
                ..found
            }
        } else {
            Found {
                value: Some(found.value.unwrap_or_default()),
                is_writable: Some(found.is_writable.unwrap_or(false)),
                ..found
            }
        };
        let is_right = match &known {
            None => is_open,
            Some(known) => self.fits(known, &found),
        };
        if !is_right {
            return Err(self.broken_promise("getOwnPropertyDescriptor"));
        }
        if found.is_open == Some(false) {
            let is_wrong = known.is_none_or(|known| {
                known.flags.has(Flags::OPEN)
                    || found.is_writable == Some(false) && known.flags.has(Flags::WRITABLE)
            });
            if is_wrong {
                return Err(self.broken_promise("getOwnPropertyDescriptor"));
            }
        }
        let flags = Flags::NONE
            .with(Flags::WRITABLE, found.is_writable == Some(true))
            .with(Flags::LISTED, found.is_listed == Some(true))
            .with(Flags::OPEN, found.is_open == Some(true))
            .with(Flags::ACCESSOR, found.is_accessor());
        Ok(Some(Own {
            value: found.value.unwrap_or_default(),
            get: found.get.unwrap_or_default(),
            set: found.set.unwrap_or_default(),
            flags,
        }))
    }

    pub(crate) fn proxy_define(
        &mut self,
        proxy: ObjectRef,
        name: Atom,
        found: &Found,
    ) -> Done<bool> {
        let (target, handler, trap) = self.trap(proxy, names::DEFINE_PROPERTY)?;
        let Some(trap) = trap else {
            return self.define(target, name, found);
        };
        let key = self.key_value(name);
        let about = self.from_found(found);
        let answer = self.call(trap, handler, &[Value::Object(target), key, about])?;
        if !self.is_true(answer) {
            return Ok(false);
        }
        let known = self.own(target, name)?;
        let is_fixed = found.is_open == Some(false);
        let is_right = match &known {
            None => self.is_open(target)? && !is_fixed,
            Some(known) => {
                let is_loose = known.flags.has(Flags::OPEN) && is_fixed;
                let is_softer = !known.is_accessor()
                    && !known.flags.has(Flags::OPEN)
                    && known.flags.has(Flags::WRITABLE)
                    && found.is_writable == Some(false);
                !is_loose && !is_softer && self.fits(known, found)
            }
        };
        if !is_right {
            return Err(self.broken_promise("defineProperty"));
        }
        Ok(true)
    }

    pub(crate) fn proxy_has(&mut self, proxy: ObjectRef, name: Atom) -> Done<bool> {
        let (target, handler, trap) = self.trap(proxy, names::HAS)?;
        let Some(trap) = trap else {
            return self.has(target, name);
        };
        let key = self.key_value(name);
        let answer = self.call(trap, handler, &[Value::Object(target), key])?;
        let answer = self.is_true(answer);
        if !answer
            && let Some(known) = self.own(target, name)?
            && (!known.flags.has(Flags::OPEN) || !self.is_open(target)?)
        {
            return Err(self.broken_promise("has"));
        }
        Ok(answer)
    }

    pub(crate) fn proxy_get(
        &mut self,
        proxy: ObjectRef,
        name: Atom,
        receiver: Value,
    ) -> Done<Value> {
        let (target, handler, trap) = self.trap(proxy, names::GET)?;
        let Some(trap) = trap else {
            return self.get_for(target, name, receiver);
        };
        let key = self.key_value(name);
        let value = self.call(trap, handler, &[Value::Object(target), key, receiver])?;
        if let Some(known) = self.own(target, name)?
            && !known.flags.has(Flags::OPEN)
        {
            let is_wrong = if known.is_accessor() {
                known.get == Value::Undefined && value != Value::Undefined
            } else {
                !known.flags.has(Flags::WRITABLE) && !self.is_same_value(value, known.value)
            };
            if is_wrong {
                return Err(self.broken_promise("get"));
            }
        }
        Ok(value)
    }

    pub(crate) fn proxy_set(
        &mut self,
        proxy: ObjectRef,
        name: Atom,
        value: Value,
        receiver: Value,
    ) -> Done<bool> {
        let (target, handler, trap) = self.trap(proxy, names::SET)?;
        let Some(trap) = trap else {
            return self.set_for(target, name, value, receiver);
        };
        let key = self.key_value(name);
        let values = [Value::Object(target), key, value, receiver];
        let answer = self.call(trap, handler, &values)?;
        if !self.is_true(answer) {
            return Ok(false);
        }
        if let Some(known) = self.own(target, name)?
            && !known.flags.has(Flags::OPEN)
        {
            let is_wrong = if known.is_accessor() {
                known.set == Value::Undefined
            } else {
                !known.flags.has(Flags::WRITABLE) && !self.is_same_value(value, known.value)
            };
            if is_wrong {
                return Err(self.broken_promise("set"));
            }
        }
        Ok(true)
    }

    pub(crate) fn proxy_delete(&mut self, proxy: ObjectRef, name: Atom) -> Done<bool> {
        let (target, handler, trap) = self.trap(proxy, names::DELETE_PROPERTY)?;
        let Some(trap) = trap else {
            return self.delete(target, name);
        };
        let key = self.key_value(name);
        let answer = self.call(trap, handler, &[Value::Object(target), key])?;
        if !self.is_true(answer) {
            return Ok(false);
        }
        if let Some(known) = self.own(target, name)?
            && (!known.flags.has(Flags::OPEN) || !self.is_open(target)?)
        {
            return Err(self.broken_promise("deleteProperty"));
        }
        Ok(true)
    }

    pub(crate) fn proxy_keys(&mut self, proxy: ObjectRef) -> Done<Vec<Atom>> {
        let (target, handler, trap) = self.trap(proxy, names::OWN_KEYS)?;
        let Some(trap) = trap else {
            return self.own_keys(target);
        };
        let answer = self.call(trap, handler, &[Value::Object(target)])?;
        let mut keys = Vec::new();
        for value in self.list_from(answer)? {
            if !matches!(value, Value::Text(_) | Value::Symbol(_)) {
                return Err(self.broken_promise("ownKeys"));
            }
            keys.push(self.to_key(value)?);
        }
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        if sorted.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(self.broken_promise("ownKeys"));
        }
        let is_open = self.is_open(target)?;
        let known = self.own_keys(target)?;
        for name in &known {
            let own = self.own(target, *name)?;
            let is_fixed = own.is_some_and(|own| !own.flags.has(Flags::OPEN));
            if (is_fixed || !is_open) && sorted.binary_search(name).is_err() {
                return Err(self.broken_promise("ownKeys"));
            }
        }
        if !is_open && known.len() != keys.len() {
            return Err(self.broken_promise("ownKeys"));
        }
        Ok(keys)
    }

    pub(crate) fn proxy_call(
        &mut self,
        proxy: ObjectRef,
        this: Value,
        values: &[Value],
    ) -> Done<Value> {
        let (target, handler, trap) = self.trap(proxy, names::APPLY)?;
        let Some(trap) = trap else {
            return self.call(Value::Object(target), this, values);
        };
        let values = self.array(values.to_vec());
        self.call(trap, handler, &[Value::Object(target), this, values])
    }

    pub(crate) fn proxy_construct(
        &mut self,
        proxy: ObjectRef,
        new_target: ObjectRef,
        values: &[Value],
    ) -> Done<Value> {
        let (target, handler, trap) = self.trap(proxy, names::CONSTRUCT)?;
        let Some(trap) = trap else {
            return self.construct(target, new_target, values);
        };
        let values = self.array(values.to_vec());
        let values = [Value::Object(target), values, Value::Object(new_target)];
        let result = self.call(trap, handler, &values)?;
        if !matches!(result, Value::Object(_)) {
            return Err(self.broken_promise("construct"));
        }
        Ok(result)
    }
}
