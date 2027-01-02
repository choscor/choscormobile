mod array;
mod bigs;
mod collections;
mod cuts;
pub mod dates;
mod errors;
mod functions;
mod global;
mod iterators;
mod json;
mod mathematics;
mod numbers;
mod objects;
mod pairs;
mod patterns;
mod promises;
mod proxies;
mod sorting;
mod speech;
mod symbols;
mod texts;
mod views;

use crate::atoms::Atom;
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Known, Mistake, Native, Thrown};
use crate::shape::Flags;

type Work = fn(&mut Engine, &Call) -> Done<Value>;

pub static GIVE: Native = method("", 0, |engine, call| Ok(engine.data(call, 0)));

static OWN: Native = method("get [Symbol.species]", 0, |_, call| Ok(call.this));

#[must_use]
pub const fn method(name: &'static str, length: u32, call: Work) -> Native {
    Native {
        name,
        length,
        call,
        makes: false,
    }
}

#[must_use]
pub const fn class(name: &'static str, length: u32, call: Work) -> Native {
    Native {
        name,
        length,
        call,
        makes: true,
    }
}

pub fn prepare(engine: &mut Engine) {
    objects::prepare(engine);
    functions::prepare(engine);
    iterators::prepare(engine);
    array::prepare(engine);
    symbols::prepare(engine);
    texts::prepare(engine);
    numbers::prepare(engine);
    bigs::prepare(engine);
    errors::prepare(engine);
    patterns::prepare(engine);
    collections::prepare(engine);
    dates::prepare(engine);
    views::prepare(engine);
    mathematics::prepare(engine);
    json::prepare(engine);
    promises::prepare(engine);
    proxies::prepare(engine);
    speech::prepare(engine);
    global::prepare(engine);
}

impl Engine {
    fn place_name(&mut self, name: &str) -> Atom {
        if let Some(symbol) = name
            .strip_prefix("[Symbol.")
            .and_then(|name| name.strip_suffix(']'))
        {
            let found = names::well_known().find(|(known, _)| *known == symbol);
            if let Some((_, atom)) = found {
                return atom;
            }
        }
        self.heap.atoms.intern(name)
    }

    pub fn add_methods(&mut self, object: ObjectRef, methods: &'static [Native]) {
        for native in methods {
            let function = Value::Object(self.native(native, &[]));
            if let Some(name) = native.name.strip_prefix("get ") {
                let name = self.place_name(name);
                let setter = methods.iter().find(|other| {
                    other.name.strip_prefix("set ") == native.name.strip_prefix("get ")
                });
                let setter = setter.map_or(Value::Undefined, |setter| {
                    Value::Object(self.native(setter, &[]))
                });
                let pair = self.accessor(function, setter);
                let flags = Flags::OPEN.and(Flags::ACCESSOR);
                self.heap.add_slot(object, name, pair, flags);
            } else if !native.name.starts_with("set ") {
                let name = self.place_name(native.name);
                let flags = if name == names::TO_PRIMITIVE {
                    Flags::OPEN
                } else if name == names::HAS_INSTANCE {
                    Flags::NONE
                } else {
                    Flags::HIDDEN
                };
                self.heap.add_slot(object, name, function, flags);
            }
        }
    }

    pub fn add_value(&mut self, object: ObjectRef, name: &str, value: Value, flags: Flags) {
        let name = self.place_name(name);
        self.heap.add_slot(object, name, value, flags);
    }

    pub fn add_tag(&mut self, object: ObjectRef, tag: &str) {
        let tag = self.heap.str(tag);
        self.heap
            .add_slot(object, names::TO_STRING_TAG, tag, Flags::OPEN);
    }

    pub fn add_global(&mut self, name: &str, value: Value) {
        self.add_value(self.global, name, value, Flags::HIDDEN);
    }

    pub fn add_class(
        &mut self,
        native: &'static Native,
        prototype: ObjectRef,
        statics: &'static [Native],
        methods: &'static [Native],
    ) -> ObjectRef {
        let class = self.native(native, &[]);
        let length = Value::Number(native.length.into());
        let name = self.heap.str(native.name);
        self.heap.object_mut(class).is_lazy = false;
        self.heap
            .add_slot(class, names::LENGTH, length, Flags::OPEN);
        self.heap.add_slot(class, names::NAME, name, Flags::OPEN);
        let own = Value::Object(prototype);
        self.heap
            .add_slot(class, names::PROTOTYPE, own, Flags::NONE);
        let own = Value::Object(class);
        self.heap
            .add_slot(prototype, names::CONSTRUCTOR, own, Flags::HIDDEN);
        self.add_methods(class, statics);
        self.add_methods(prototype, methods);
        class
    }

    pub fn add_global_class(
        &mut self,
        native: &'static Native,
        known: Known,
        statics: &'static [Native],
        methods: &'static [Native],
    ) -> ObjectRef {
        let prototype = self.fresh_prototype(known, Known::Object);
        let class = self.add_class(native, prototype, statics, methods);
        self.add_global(native.name, Value::Object(class));
        class
    }

    fn fresh_prototype(&mut self, known: Known, parent: Known) -> ObjectRef {
        let parent = self.known(parent);
        let prototype = self.heap.plain(Some(parent), Kind::Plain);
        self.set_known(known, prototype);
        prototype
    }

    fn add_species(&mut self, class: ObjectRef) {
        let getter = Value::Object(self.native(&OWN, &[]));
        let pair = self.accessor(getter, Value::Undefined);
        let flags = Flags::OPEN.and(Flags::ACCESSOR);
        self.heap.add_slot(class, names::SPECIES, pair, flags);
    }

    pub fn wrong(&mut self, text: &str) -> Thrown {
        self.mistake(Mistake::Type, text)
    }

    pub fn out_of_range(&mut self, text: &str) -> Thrown {
        self.mistake(Mistake::Range, text)
    }

    fn only_new(&mut self, call: &Call) -> Done<ObjectRef> {
        if let Some(new_target) = call.new_target {
            return Ok(new_target);
        }
        let name = match &self.heap.object(call.function).kind {
            Kind::Native(native, _) => native.name,
            _ => "",
        };
        let text = alloc::format!("Constructor {name} requires 'new'");
        Err(self.wrong(&text))
    }

    pub fn callable(&mut self, value: Value) -> Done<Value> {
        if self.is_callable(value) {
            return Ok(value);
        }
        let what = self.describe(value);
        let text = alloc::format!("{what} is not a function");
        Err(self.wrong(&text))
    }

    pub fn method_of(&mut self, holder: Value, name: Atom) -> Done<Option<Value>> {
        let method = self.get(holder, name)?;
        if method.is_nothing() {
            return Ok(None);
        }
        self.callable(method).map(Some)
    }

    pub fn invoke(&mut self, holder: Value, name: &str, values: &[Value]) -> Done<Value> {
        let name = self.place_name(name);
        let method = self.get(holder, name)?;
        self.call(method, holder, values)
    }

    fn object_argument(&mut self, value: Value) -> Done<ObjectRef> {
        if let Value::Object(object) = value {
            return Ok(object);
        }
        let what = self.describe(value);
        let text = alloc::format!("{what} is not an object");
        Err(self.wrong(&text))
    }

    pub fn species(&mut self, object: ObjectRef, other: Value) -> Done<Value> {
        let class = self.get(Value::Object(object), names::CONSTRUCTOR)?;
        if class == Value::Undefined {
            return Ok(other);
        }
        self.object_argument(class)?;
        let species = self.get(class, names::SPECIES)?;
        if species.is_nothing() {
            return Ok(other);
        }
        if self.is_constructor(species) {
            return Ok(species);
        }
        Err(self.not_a_constructor(species))
    }

    pub fn make(&mut self, class: Value, values: &[Value]) -> Done<Value> {
        match class {
            Value::Object(class) if self.is_constructor(Value::Object(class)) => {
                self.construct(class, class, values)
            }
            _ => Err(self.not_a_constructor(class)),
        }
    }

    pub fn keep(&mut self, values: &[Value]) {
        self.heap.kept.extend_from_slice(values);
    }

    pub fn put(&mut self, object: ObjectRef, name: &str, value: Value) -> Done<()> {
        let name = self.heap.atoms.intern(name);
        self.define_or_throw(object, name, value, Flags::ALL)
    }

    pub fn is_array(&mut self, value: Value) -> Done<bool> {
        let Value::Object(mut object) = value else {
            return Ok(false);
        };
        loop {
            match &self.heap.object(object).kind {
                Kind::Array => return Ok(true),
                Kind::Proxy(pair) => match pair.0 {
                    Some(target) => object = target,
                    None => return Err(self.wrong("Cannot use a proxy that has been revoked")),
                },
                _ => return Ok(false),
            }
        }
    }
}

#[must_use]
pub fn composed(text: &str) -> alloc::string::String {
    global::normalized(&crate::letters::Letters::of(text), false).text()
}
