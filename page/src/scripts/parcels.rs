use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::letters::Letters;
use choscormobile_script::object::{Kind, Number};
use choscormobile_script::shape::Flags;
use choscormobile_script::{Done, Engine, Thrown, names};

use super::{fail, option, string, text_of};

const DEEPEST: u32 = 200;

#[derive(Clone, Debug)]
enum Item {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Text(Letters),
    Big(String),
    Thing(usize),
}

#[derive(Clone, Debug)]
enum Thing {
    Plain(Vec<(Letters, Item)>),
    Array(f64, Vec<(Letters, Item)>),
    Table(&'static str, Vec<Item>),
    Made(String, Vec<Item>),
    Bytes(Vec<u8>),
    Port(u32),
}

#[derive(Clone, Debug)]
pub struct Parcel {
    whole: Item,
    things: Vec<Thing>,
    ports: Vec<u32>,
}

struct Packer<'p> {
    known: BTreeMap<ObjectRef, usize>,
    things: Vec<Thing>,
    ports: &'p [(ObjectRef, u32)],
    depth: u32,
}

fn refused(engine: &mut Engine) -> Thrown {
    fail(engine, "DataCloneError", "The value could not be cloned")
}

const fn view_name(number: Number) -> &'static str {
    match number {
        Number::I8 => "Int8Array",
        Number::U8 => "Uint8Array",
        Number::Clamped => "Uint8ClampedArray",
        Number::I16 => "Int16Array",
        Number::U16 => "Uint16Array",
        Number::I32 => "Int32Array",
        Number::U32 => "Uint32Array",
        Number::F16 => "Float16Array",
        Number::F32 => "Float32Array",
        Number::F64 => "Float64Array",
        Number::I64 => "BigInt64Array",
        Number::U64 => "BigUint64Array",
    }
}

impl Packer<'_> {
    fn pack(&mut self, engine: &mut Engine, value: Value) -> Done<Item> {
        engine.count_step()?;
        Ok(match value {
            Value::Undefined => Item::Undefined,
            Value::Null => Item::Null,
            Value::Bool(value) => Item::Bool(value),
            Value::Number(value) => Item::Number(value),
            Value::Text(_) => Item::Text(engine.letters(value)?),
            Value::Big(_) => Item::Big(text_of(engine, value)?),
            Value::Object(object) => {
                if let Some(known) = self.known.get(&object) {
                    return Ok(Item::Thing(*known));
                }
                if self.depth > DEEPEST {
                    return Err(engine.out_of_range("Maximum call stack size exceeded"));
                }
                let place = self.things.len();
                self.known.insert(object, place);
                self.things.push(Thing::Plain(Vec::new()));
                self.depth += 1;
                let thing = self.thing(engine, object)?;
                self.depth -= 1;
                self.things[place] = thing;
                Item::Thing(place)
            }
            _ => return Err(refused(engine)),
        })
    }

    fn entries(&mut self, engine: &mut Engine, object: ObjectRef) -> Done<Vec<(Letters, Item)>> {
        let mut entries = Vec::new();
        for key in engine.listed_keys(object)? {
            let value = engine.get(Value::Object(object), key)?;
            let name = engine.heap.atoms.letters(key);
            entries.push((name, self.pack(engine, value)?));
        }
        Ok(entries)
    }

    fn thing(&mut self, engine: &mut Engine, object: ObjectRef) -> Done<Thing> {
        if let Some((_, port)) = self.ports.iter().find(|(known, _)| *known == object) {
            return Ok(Thing::Port(*port));
        }
        let value = Value::Object(object);
        let (view, is_data) = match &engine.heap.object(object).kind {
            Kind::Plain => return Ok(Thing::Plain(self.entries(engine, object)?)),
            Kind::Array => {
                let length = engine.length_of(object)?;
                return Ok(Thing::Array(length, self.entries(engine, object)?));
            }
            Kind::Buffer(bytes) => return Ok(Thing::Bytes(bytes.clone())),
            Kind::Date(time) => {
                let time = Item::Number(*time);
                return Ok(Thing::Made("Date".into(), Vec::from([time])));
            }
            Kind::Map(_) => return self.table(engine, value, "Map"),
            Kind::Set(_) => return self.table(engine, value, "Set"),
            Kind::Error => return self.parts(engine, value, None, &["message"]),
            Kind::Pattern(_) => {
                return self.parts(engine, value, Some("RegExp"), &["source", "flags"]);
            }
            Kind::View(view) => (**view, false),
            Kind::Data(view) => (**view, true),
            _ => return Err(refused(engine)),
        };
        let name = if is_data {
            "DataView"
        } else {
            view_name(view.number)
        };
        let length = if is_data { "byteLength" } else { "length" };
        let length = option(engine, value, length)?;
        let start = option(engine, value, "byteOffset")?;
        let parts = [Value::Object(view.buffer), start, length];
        let mut items = Vec::new();
        for part in parts {
            items.push(self.pack(engine, part)?);
        }
        Ok(Thing::Made(name.into(), items))
    }

    fn table(&mut self, engine: &mut Engine, value: Value, name: &'static str) -> Done<Thing> {
        let mut values = Vec::new();
        engine.each(value, |engine, value| {
            engine.keep(&[value]);
            values.push(value);
            Ok(true)
        })?;
        let mut items = Vec::new();
        for value in values {
            items.push(self.pack(engine, value)?);
        }
        Ok(Thing::Table(name, items))
    }

    fn parts(
        &mut self,
        engine: &mut Engine,
        value: Value,
        name: Option<&str>,
        parts: &[&str],
    ) -> Done<Thing> {
        let name = if let Some(name) = name {
            name.into()
        } else {
            let name = option(engine, value, "name")?;
            let name = text_of(engine, name)?;
            let known = [
                "TypeError",
                "RangeError",
                "SyntaxError",
                "ReferenceError",
                "EvalError",
                "URIError",
            ];
            if known.contains(&name.as_str()) {
                name
            } else {
                "Error".into()
            }
        };
        let mut items = Vec::new();
        for part in parts {
            let value = option(engine, value, part)?;
            items.push(self.pack(engine, value)?);
        }
        Ok(Thing::Made(name, items))
    }
}

pub fn pack(engine: &mut Engine, value: Value, ports: &[(ObjectRef, u32)]) -> Done<Parcel> {
    let mut packer = Packer {
        known: BTreeMap::new(),
        things: Vec::new(),
        ports,
        depth: 0,
    };
    let whole = packer.pack(engine, value)?;
    Ok(Parcel {
        whole,
        things: packer.things,
        ports: ports.iter().map(|(_, port)| *port).collect(),
    })
}

struct Opener<'p> {
    parcel: &'p Parcel,
    made: Vec<Option<Value>>,
    ports: &'p [Value],
}

impl Opener<'_> {
    fn open(&mut self, engine: &mut Engine, item: &Item) -> Done<Value> {
        engine.count_step()?;
        let value = match item {
            Item::Undefined => Value::Undefined,
            Item::Null => Value::Null,
            Item::Bool(value) => Value::Bool(*value),
            Item::Number(value) => Value::Number(*value),
            Item::Text(text) => engine.heap.text(text.clone()),
            Item::Big(text) => {
                let text = string(engine, text);
                let global = Value::Object(engine.global);
                engine.invoke(global, "BigInt", &[text])?
            }
            Item::Thing(place) => return self.thing(engine, *place),
        };
        engine.keep(&[value]);
        Ok(value)
    }

    fn fill(
        &mut self,
        engine: &mut Engine,
        object: ObjectRef,
        entries: &[(Letters, Item)],
    ) -> Done<()> {
        for (name, item) in entries {
            let value = self.open(engine, item)?;
            let name = engine.heap.atoms.intern_letters(name);
            engine.define_value(object, name, value, Flags::ALL)?;
        }
        Ok(())
    }

    fn thing(&mut self, engine: &mut Engine, place: usize) -> Done<Value> {
        if let Some(known) = self.made[place] {
            return Ok(known);
        }
        let parcel = self.parcel;
        let mut remember = |engine: &mut Engine, value: Value| {
            engine.keep(&[value]);
            self.made[place] = Some(value);
        };
        match &parcel.things[place] {
            Thing::Plain(entries) => {
                let object = engine.new_object();
                remember(engine, Value::Object(object));
                self.fill(engine, object, entries)?;
                Ok(Value::Object(object))
            }
            Thing::Array(length, entries) => {
                let array = engine.array(Vec::new());
                remember(engine, array);
                if let Value::Object(object) = array {
                    engine.set(array, names::LENGTH, Value::Number(*length))?;
                    self.fill(engine, object, entries)?;
                }
                Ok(array)
            }
            Thing::Bytes(bytes) => {
                let buffer = Value::Object(engine.buffer(bytes.clone()));
                remember(engine, buffer);
                Ok(buffer)
            }
            Thing::Port(port) => {
                let place = parcel.ports.iter().position(|known| known == port);
                let value = place.and_then(|place| self.ports.get(place)).copied();
                Ok(value.unwrap_or_default())
            }
            Thing::Table(name, items) => {
                let table = build(engine, name, &[])?;
                remember(engine, table);
                for item in items {
                    let value = self.open(engine, item)?;
                    if let (&"Map", Value::Object(pair)) = (name, value) {
                        let pair = [engine.at(pair, 0.0)?, engine.at(pair, 1.0)?];
                        engine.invoke(table, "set", &pair)?;
                    } else {
                        engine.invoke(table, "add", &[value])?;
                    }
                }
                Ok(table)
            }
            Thing::Made(name, items) => {
                let mut values = Vec::new();
                for item in items {
                    values.push(self.open(engine, item)?);
                }
                let value = build(engine, name, &values)?;
                engine.keep(&[value]);
                self.made[place] = Some(value);
                Ok(value)
            }
        }
    }
}

fn build(engine: &mut Engine, name: &str, values: &[Value]) -> Done<Value> {
    let global = Value::Object(engine.global);
    let class = option(engine, global, name)?;
    engine.make(class, values)
}

impl Parcel {
    #[must_use]
    pub fn ports(&self) -> &[u32] {
        &self.ports
    }

    pub fn open(&self, engine: &mut Engine, ports: &[Value]) -> Done<Value> {
        let mut opener = Opener {
            parcel: self,
            made: Vec::new(),
            ports,
        };
        opener.made.resize(self.things.len(), None);
        opener.open(engine, &self.whole)
    }
}
