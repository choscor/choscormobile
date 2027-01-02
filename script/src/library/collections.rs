use super::{class, method};
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::numbers;
use crate::object::{Kind, Walk, Walked};
use crate::run::{Call, Done, Engine, Known, Native};
use crate::shape::Flags;
use crate::table::Table;
use alloc::boxed::Box;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Map,
    Set,
    WeakMap,
    WeakSet,
}

static MAP: Native = class("Map", 0, |engine, call| engine.new_table(call, Sort::Map));
static SET: Native = class("Set", 0, |engine, call| engine.new_table(call, Sort::Set));
static WEAK_MAP: Native = class("WeakMap", 0, |engine, call| {
    engine.new_table(call, Sort::WeakMap)
});
static WEAK_SET: Native = class("WeakSet", 0, |engine, call| {
    engine.new_table(call, Sort::WeakSet)
});

static WEAK_REF: Native = class("WeakRef", 1, |engine, call| {
    let class = engine.only_new(call)?;
    let target = engine.argument(call, 0);
    engine.may_be_weak(target)?;
    let prototype = engine.prototype_of(class, Known::WeakRef)?;
    let object = engine.heap.plain(Some(prototype), Kind::WeakRef(target));
    Ok(Value::Object(object))
});

static CLEANER: Native = class("FinalizationRegistry", 1, |engine, call| {
    let class = engine.only_new(call)?;
    let work = engine.argument(call, 0);
    engine.callable(work)?;
    let prototype = engine.prototype_of(class, Known::Cleaner)?;
    let object = engine.heap.plain(Some(prototype), Kind::Cleaner(work));
    Ok(Value::Object(object))
});

static GROUP_BY: &[Native] = &[method("groupBy", 2, |engine, call| {
    let (values, work) = (engine.argument(call, 0), engine.argument(call, 1));
    engine.callable(work)?;
    let prototype = engine.known(Known::Map);
    let map = engine
        .heap
        .plain(Some(prototype), Kind::Map(Box::default()));
    let mut place = 0.0;
    engine.each(values, |engine, value| {
        let key = engine.call(work, Value::Undefined, &[value, Value::Number(place)])?;
        place += 1.0;
        if let Some(Value::Object(group)) = engine.table_get(map, key) {
            engine.append(group, value);
        } else {
            let group = engine.array(Vec::from([value]));
            engine.table_set(map, key, group);
        }
        Ok(true)
    })?;
    Ok(Value::Object(map))
})];

static MAP_METHODS: &[Native] = &[
    method("clear", 0, |e, c| e.clear_table(c, Sort::Map)),
    method("delete", 1, |e, c| e.remove_key(c, Sort::Map)),
    method("entries", 0, |e, c| {
        e.walk_table(c, Sort::Map, Walked::Entries)
    }),
    method("forEach", 1, |e, c| e.each_entry(c, Sort::Map)),
    method("get", 1, |e, c| {
        let table = e.this_table(c, Sort::Map)?;
        let key = e.argument(c, 0);
        Ok(e.table_get(table, key).unwrap_or_default())
    }),
    method("has", 1, |e, c| e.has_key(c, Sort::Map)),
    method("keys", 0, |e, c| e.walk_table(c, Sort::Map, Walked::Keys)),
    method("set", 2, |e, c| {
        let table = e.this_table(c, Sort::Map)?;
        let (key, value) = (e.argument(c, 0), e.argument(c, 1));
        e.table_set(table, key, value);
        Ok(c.this)
    }),
    method("get size", 0, |e, c| e.count_entries(c, Sort::Map)),
    method("values", 0, |e, c| {
        e.walk_table(c, Sort::Map, Walked::Values)
    }),
    method("getOrInsert", 2, |e, c| {
        e.get_or_insert(c, Sort::Map, false)
    }),
    method("getOrInsertComputed", 2, |e, c| {
        e.get_or_insert(c, Sort::Map, true)
    }),
];

static SET_METHODS: &[Native] = &[
    method("add", 1, |e, c| {
        let table = e.this_table(c, Sort::Set)?;
        let key = e.argument(c, 0);
        e.table_set(table, key, Value::Undefined);
        Ok(c.this)
    }),
    method("clear", 0, |e, c| e.clear_table(c, Sort::Set)),
    method("delete", 1, |e, c| e.remove_key(c, Sort::Set)),
    method("entries", 0, |e, c| {
        e.walk_table(c, Sort::Set, Walked::Entries)
    }),
    method("forEach", 1, |e, c| e.each_entry(c, Sort::Set)),
    method("has", 1, |e, c| e.has_key(c, Sort::Set)),
    method("get size", 0, |e, c| e.count_entries(c, Sort::Set)),
    method("values", 0, |e, c| {
        e.walk_table(c, Sort::Set, Walked::Values)
    }),
    method("union", 1, |e, c| {
        let (_, other) = e.two_sets(c)?;
        let result = e.copy_set(c)?;
        e.each_other(&other, &mut |engine, key| {
            engine.table_set(result, key, Value::Undefined);
            Ok(true)
        })?;
        Ok(Value::Object(result))
    }),
    method("intersection", 1, |e, c| {
        let (own, other) = e.two_sets(c)?;
        let result = e.fresh_set();
        if numbers::from_usize(e.table_count(own)) <= other.size {
            e.each_own(own, &mut |engine, key| {
                if engine.other_has(&other, key)? {
                    engine.table_set(result, key, Value::Undefined);
                }
                Ok(true)
            })?;
        } else {
            e.each_other(&other, &mut |engine, key| {
                if engine.table_get(own, key).is_some() {
                    engine.table_set(result, key, Value::Undefined);
                }
                Ok(true)
            })?;
        }
        Ok(Value::Object(result))
    }),
    method("difference", 1, |e, c| {
        let (own, other) = e.two_sets(c)?;
        let result = e.copy_set(c)?;
        if numbers::from_usize(e.table_count(own)) <= other.size {
            e.each_own(own, &mut |engine, key| {
                if engine.other_has(&other, key)? {
                    engine.table_remove(result, key);
                }
                Ok(true)
            })?;
        } else {
            e.each_other(&other, &mut |engine, key| {
                engine.table_remove(result, key);
                Ok(true)
            })?;
        }
        Ok(Value::Object(result))
    }),
    method("symmetricDifference", 1, |e, c| {
        let (own, other) = e.two_sets(c)?;
        let result = e.copy_set(c)?;
        e.each_other(&other, &mut |engine, key| {
            if engine.table_get(own, key).is_some() {
                engine.table_remove(result, key);
            } else {
                engine.table_set(result, key, Value::Undefined);
            }
            Ok(true)
        })?;
        Ok(Value::Object(result))
    }),
    method("isSubsetOf", 1, |e, c| {
        let (own, other) = e.two_sets(c)?;
        if numbers::from_usize(e.table_count(own)) > other.size {
            return Ok(Value::Bool(false));
        }
        let mut is_right = true;
        e.each_own(own, &mut |engine, key| {
            is_right = engine.other_has(&other, key)?;
            Ok(is_right)
        })?;
        Ok(Value::Bool(is_right))
    }),
    method("isSupersetOf", 1, |e, c| {
        let (own, other) = e.two_sets(c)?;
        if numbers::from_usize(e.table_count(own)) < other.size {
            return Ok(Value::Bool(false));
        }
        let mut is_right = true;
        e.each_other(&other, &mut |engine, key| {
            is_right = engine.table_get(own, key).is_some();
            Ok(is_right)
        })?;
        Ok(Value::Bool(is_right))
    }),
    method("isDisjointFrom", 1, |e, c| {
        let (own, other) = e.two_sets(c)?;
        let mut is_right = true;
        if numbers::from_usize(e.table_count(own)) <= other.size {
            e.each_own(own, &mut |engine, key| {
                is_right = !engine.other_has(&other, key)?;
                Ok(is_right)
            })?;
        } else {
            e.each_other(&other, &mut |engine, key| {
                is_right = engine.table_get(own, key).is_none();
                Ok(is_right)
            })?;
        }
        Ok(Value::Bool(is_right))
    }),
];

static WEAK_MAP_METHODS: &[Native] = &[
    method("delete", 1, |e, c| e.remove_key(c, Sort::WeakMap)),
    method("get", 1, |e, c| {
        let table = e.this_table(c, Sort::WeakMap)?;
        let key = e.argument(c, 0);
        Ok(e.table_get(table, key).unwrap_or_default())
    }),
    method("has", 1, |e, c| e.has_key(c, Sort::WeakMap)),
    method("set", 2, |e, c| {
        let table = e.this_table(c, Sort::WeakMap)?;
        let (key, value) = (e.argument(c, 0), e.argument(c, 1));
        e.may_be_weak(key)?;
        e.table_set(table, key, value);
        Ok(c.this)
    }),
    method("getOrInsert", 2, |e, c| {
        e.get_or_insert(c, Sort::WeakMap, false)
    }),
    method("getOrInsertComputed", 2, |e, c| {
        e.get_or_insert(c, Sort::WeakMap, true)
    }),
];

static WEAK_SET_METHODS: &[Native] = &[
    method("add", 1, |e, c| {
        let table = e.this_table(c, Sort::WeakSet)?;
        let key = e.argument(c, 0);
        e.may_be_weak(key)?;
        e.table_set(table, key, Value::Undefined);
        Ok(c.this)
    }),
    method("delete", 1, |e, c| e.remove_key(c, Sort::WeakSet)),
    method("has", 1, |e, c| e.has_key(c, Sort::WeakSet)),
];

static WEAK_REF_METHODS: &[Native] = &[method("deref", 0, |engine, call| {
    if let Value::Object(object) = call.this
        && let Kind::WeakRef(target) = engine.heap.object(object).kind
    {
        return Ok(target);
    }
    Err(engine.wrong("This is not a WeakRef"))
})];

static CLEANER_METHODS: &[Native] = &[
    method("register", 2, |engine, call| {
        engine.this_cleaner(call)?;
        let (target, held) = (engine.argument(call, 0), engine.argument(call, 1));
        engine.may_be_weak(target)?;
        if engine.is_same_value(target, held) {
            return Err(engine.wrong("The target and the held value must not be the same"));
        }
        let token = engine.argument(call, 2);
        if token != Value::Undefined {
            engine.may_be_weak(token)?;
        }
        Ok(Value::Undefined)
    }),
    method("unregister", 1, |engine, call| {
        engine.this_cleaner(call)?;
        let token = engine.argument(call, 0);
        engine.may_be_weak(token)?;
        Ok(Value::Bool(false))
    }),
];

static STEPS: &[Native] = &[method("next", 0, |engine, call| {
    let (holder, place, what) = engine.walk_state(call.this, |walk| match walk {
        Walk::Table {
            holder,
            place,
            what,
        } => Some((*holder, *place, *what)),
        _ => None,
    })?;
    let Some(table) = holder else {
        return Ok(engine.step_result(None));
    };
    let (entry, is_set) = match &engine.heap.object(table).kind {
        Kind::Map(table) => (table.after(place), false),
        Kind::Set(table) => (table.after(place), true),
        _ => (None, false),
    };
    engine.walk_state(call.this, |walk| {
        if let Walk::Table { holder, place, .. } = walk {
            match entry {
                Some((next, ..)) => *place = next,
                None => *holder = None,
            }
        }
        Some(())
    })?;
    let Some((_, key, value)) = entry else {
        return Ok(engine.step_result(None));
    };
    let value = if is_set { key } else { value };
    let value = match what {
        Walked::Keys => key,
        Walked::Values => value,
        Walked::Entries => engine.array(Vec::from([key, value])),
    };
    Ok(engine.step_result(Some(value)))
})];

struct Other {
    object: Value,
    has: Value,
    keys: Value,
    size: f64,
}

type Work<'a> = &'a mut dyn FnMut(&mut Engine, Value) -> Done<bool>;

pub fn prepare(engine: &mut Engine) {
    type Entry = (&'static Native, Known, &'static [Native], &'static [Native]);
    let classes: [Entry; 6] = [
        (&MAP, Known::Map, GROUP_BY, MAP_METHODS),
        (&SET, Known::Set, &[], SET_METHODS),
        (&WEAK_MAP, Known::WeakMap, &[], WEAK_MAP_METHODS),
        (&WEAK_SET, Known::WeakSet, &[], WEAK_SET_METHODS),
        (&WEAK_REF, Known::WeakRef, &[], WEAK_REF_METHODS),
        (&CLEANER, Known::Cleaner, &[], CLEANER_METHODS),
    ];
    for (native, known, statics, methods) in classes {
        let class = engine.add_global_class(native, known, statics, methods);
        let prototype = engine.known(known);
        engine.add_tag(prototype, native.name);
        let (from, to) = match known {
            Known::Map => ("entries", names::ITERATOR),
            Known::Set => ("values", names::ITERATOR),
            _ => continue,
        };
        engine.add_species(class);
        let from = engine.heap.atoms.intern(from);
        let value = engine.own_data(prototype, from).unwrap_or_default();
        engine.heap.add_slot(prototype, to, value, Flags::HIDDEN);
        if known == Known::Set {
            engine
                .heap
                .add_slot(prototype, names::KEYS, value, Flags::HIDDEN);
        }
    }
    for (known, tag) in [
        (Known::MapIterator, "Map Iterator"),
        (Known::SetIterator, "Set Iterator"),
    ] {
        let prototype = engine.fresh_prototype(known, Known::Iterator);
        engine.add_methods(prototype, STEPS);
        engine.add_tag(prototype, tag);
    }
}

impl Engine {
    fn hash(&mut self, key: Value) -> (Value, u32) {
        let mix = |kind: u32, value: u32| {
            (value.wrapping_mul(0x9E37_79B1) ^ kind).wrapping_mul(0x85EB_CA6B) >> 3
        };
        match key {
            Value::Number(number) => {
                let number = if number == 0.0 { 0.0 } else { number };
                let bits = if number.is_nan() {
                    f64::NAN.to_bits()
                } else {
                    number.to_bits()
                };
                let bits = (bits ^ bits >> 32) & 0xFFFF_FFFF;
                let low = u32::try_from(bits).unwrap_or(0);
                (Value::Number(number), mix(1, low))
            }
            Value::Text(text) => (key, mix(2, self.heap.letters(text).hash())),
            Value::Object(object) => (key, mix(3, object.0)),
            Value::Symbol(atom) => (key, mix(4, atom.number())),
            Value::Big(big) => {
                let low = self.heap.in_big(big).wrapped() & 0xFFFF_FFFF;
                (key, mix(5, u32::try_from(low).unwrap_or(0)))
            }
            Value::Bool(value) => (key, mix(6, value.into())),
            Value::Null => (key, 7),
            _ => (key, 8),
        }
    }

    fn with_table<T>(
        &mut self,
        object: ObjectRef,
        key: Value,
        work: impl FnOnce(&mut Table, &dyn Fn(Value) -> bool, Value, u32) -> T,
    ) -> Option<T> {
        let (key, hash) = self.hash(key);
        let kind = core::mem::take(&mut self.heap.object_mut(object).kind);
        let (mut table, back): (_, fn(Box<Table>) -> Kind) = match kind {
            Kind::Map(table) => (table, Kind::Map),
            Kind::Set(table) => (table, Kind::Set),
            Kind::WeakMap(table) => (table, Kind::WeakMap),
            kind => {
                self.heap.object_mut(object).kind = kind;
                return None;
            }
        };
        let heap = &self.heap;
        let is_same = |other: Value| match (key, other) {
            (Value::Number(one), Value::Number(two)) => one == two || one.is_nan() && two.is_nan(),
            (Value::Text(one), Value::Text(two)) => heap.are_same(one, two).unwrap_or(false),
            (Value::Big(one), Value::Big(two)) => heap.in_big(one) == heap.in_big(two),
            (one, two) => one == two,
        };
        let result = work(&mut table, &is_same, key, hash);
        self.heap.object_mut(object).kind = back(table);
        Some(result)
    }

    pub fn table_get(&mut self, object: ObjectRef, key: Value) -> Option<Value> {
        self.with_table(object, key, |table, is_same, _, hash| {
            table.get(hash, is_same)
        })?
    }

    pub fn table_set(&mut self, object: ObjectRef, key: Value, value: Value) {
        self.with_table(object, key, |table, is_same, key, hash| {
            table.set(hash, key, value, is_same);
        });
        self.heap.count(48);
    }

    fn table_remove(&mut self, object: ObjectRef, key: Value) -> bool {
        self.with_table(object, key, |table, is_same, _, hash| {
            table.remove(hash, is_same)
        })
        .unwrap_or(false)
    }

    fn table_count(&self, object: ObjectRef) -> usize {
        match &self.heap.object(object).kind {
            Kind::Map(table) | Kind::Set(table) => table.count(),
            _ => 0,
        }
    }

    fn may_be_weak(&mut self, value: Value) -> Done<()> {
        let is_right = match value {
            Value::Object(_) => true,
            Value::Symbol(symbol) => self.shared_name(symbol).is_none(),
            _ => false,
        };
        if is_right {
            return Ok(());
        }
        Err(self.wrong("Invalid value used as weak key"))
    }

    fn this_table(&mut self, call: &Call, sort: Sort) -> Done<ObjectRef> {
        if let Value::Object(object) = call.this {
            let here = self.heap.object(object);
            let is_right = match &here.kind {
                Kind::Map(_) => sort == Sort::Map,
                Kind::Set(_) => sort == Sort::Set,
                Kind::WeakMap(_) => {
                    sort == if here.is_fixed {
                        Sort::WeakSet
                    } else {
                        Sort::WeakMap
                    }
                }
                _ => false,
            };
            if is_right {
                return Ok(object);
            }
        }
        Err(self.wrong("Method called on an incompatible receiver"))
    }

    fn this_cleaner(&mut self, call: &Call) -> Done<()> {
        if let Value::Object(object) = call.this
            && let Kind::Cleaner(_) = self.heap.object(object).kind
        {
            return Ok(());
        }
        Err(self.wrong("This is not a FinalizationRegistry"))
    }

    fn new_table(&mut self, call: &Call, sort: Sort) -> Done<Value> {
        let class = self.only_new(call)?;
        let (known, kind) = match sort {
            Sort::Map => (Known::Map, Kind::Map(Box::default())),
            Sort::Set => (Known::Set, Kind::Set(Box::default())),
            Sort::WeakMap => (Known::WeakMap, Kind::WeakMap(Box::default())),
            Sort::WeakSet => (Known::WeakSet, Kind::WeakMap(Box::default())),
        };
        let prototype = self.prototype_of(class, known)?;
        let object = self.heap.plain(Some(prototype), kind);
        self.heap.object_mut(object).is_fixed = sort == Sort::WeakSet;
        let own = Value::Object(object);
        let values = self.argument(call, 0);
        if values.is_nothing() {
            return Ok(own);
        }
        let is_map = matches!(sort, Sort::Map | Sort::WeakMap);
        let adder = self.get(own, if is_map { names::SET } else { names::ADD })?;
        self.callable(adder)?;
        self.each(values, |engine, value| {
            if is_map {
                engine.object_argument(value)?;
                let key = engine.item(value, Value::Number(0.0))?;
                let value = engine.item(value, Value::Number(1.0))?;
                engine.call(adder, own, &[key, value])?;
            } else {
                engine.call(adder, own, &[value])?;
            }
            Ok(true)
        })?;
        Ok(own)
    }

    fn clear_table(&mut self, call: &Call, sort: Sort) -> Done<Value> {
        let object = self.this_table(call, sort)?;
        if let Kind::Map(table) | Kind::Set(table) = &mut self.heap.object_mut(object).kind {
            table.clear();
        }
        Ok(Value::Undefined)
    }

    fn remove_key(&mut self, call: &Call, sort: Sort) -> Done<Value> {
        let object = self.this_table(call, sort)?;
        let key = self.argument(call, 0);
        Ok(Value::Bool(self.table_remove(object, key)))
    }

    fn has_key(&mut self, call: &Call, sort: Sort) -> Done<Value> {
        let object = self.this_table(call, sort)?;
        let key = self.argument(call, 0);
        Ok(Value::Bool(self.table_get(object, key).is_some()))
    }

    fn count_entries(&mut self, call: &Call, sort: Sort) -> Done<Value> {
        let object = self.this_table(call, sort)?;
        let count = self.table_count(object);
        Ok(Value::Number(numbers::from_usize(count)))
    }

    fn walk_table(&mut self, call: &Call, sort: Sort, what: Walked) -> Done<Value> {
        let object = self.this_table(call, sort)?;
        let known = if sort == Sort::Map {
            Known::MapIterator
        } else {
            Known::SetIterator
        };
        let walk = Walk::Table {
            holder: Some(object),
            place: 0,
            what,
        };
        Ok(self.walk(known, walk))
    }

    fn get_or_insert(&mut self, call: &Call, sort: Sort, is_work: bool) -> Done<Value> {
        let object = self.this_table(call, sort)?;
        let (key, mut value) = (self.argument(call, 0), self.argument(call, 1));
        if sort == Sort::WeakMap {
            self.may_be_weak(key)?;
        }
        if is_work {
            self.callable(value)?;
        }
        if let Some(known) = self.table_get(object, key) {
            return Ok(known);
        }
        if is_work {
            let (key, _) = self.hash(key);
            value = self.call(value, Value::Undefined, &[key])?;
        }
        self.table_set(object, key, value);
        Ok(value)
    }

    fn entry_after(&self, object: ObjectRef, place: usize) -> Option<(usize, Value, Value)> {
        match &self.heap.object(object).kind {
            Kind::Map(table) | Kind::Set(table) => table.after(place),
            _ => None,
        }
    }

    fn each_entry(&mut self, call: &Call, sort: Sort) -> Done<Value> {
        let object = self.this_table(call, sort)?;
        let (work, this) = (self.argument(call, 0), self.argument(call, 1));
        self.callable(work)?;
        let mut place = 0;
        while let Some((next, key, value)) = self.entry_after(object, place) {
            place = next;
            let value = if sort == Sort::Set { key } else { value };
            self.call(work, this, &[value, key, call.this])?;
            self.count_step()?;
        }
        Ok(Value::Undefined)
    }

    fn fresh_set(&mut self) -> ObjectRef {
        let prototype = self.known(Known::Set);
        self.heap.plain(Some(prototype), Kind::Set(Box::default()))
    }

    fn copy_set(&mut self, call: &Call) -> Done<ObjectRef> {
        let own = self.this_table(call, Sort::Set)?;
        let result = self.fresh_set();
        self.each_own(own, &mut |engine, key| {
            engine.table_set(result, key, Value::Undefined);
            Ok(true)
        })?;
        Ok(result)
    }

    fn two_sets(&mut self, call: &Call) -> Done<(ObjectRef, Other)> {
        let own = self.this_table(call, Sort::Set)?;
        let object = self.argument(call, 0);
        self.object_argument(object)?;
        let size = self.get(object, names::SIZE)?;
        let size = self.to_number(size)?;
        if size.is_nan() {
            return Err(self.wrong("The 'size' property must be a number"));
        }
        let size = numbers::to_whole(size);
        if size < 0.0 {
            return Err(self.out_of_range("The 'size' property must not be negative"));
        }
        let has = self.get(object, names::HAS)?;
        self.callable(has)?;
        let keys = self.get(object, names::KEYS)?;
        self.callable(keys)?;
        let other = Other {
            object,
            has,
            keys,
            size,
        };
        Ok((own, other))
    }

    fn other_has(&mut self, other: &Other, key: Value) -> Done<bool> {
        let answer = self.call(other.has, other.object, &[key])?;
        Ok(self.is_true(answer))
    }

    fn each_other(&mut self, other: &Other, work: Work) -> Done<()> {
        let keys = self.call(other.keys, other.object, &[])?;
        let (iterator, next) = self.with_next(keys)?;
        self.each_of(iterator, next, work)
    }

    fn each_own(&mut self, own: ObjectRef, work: Work) -> Done<()> {
        let mut place = 0;
        while let Some((next, key, _)) = self.entry_after(own, place) {
            place = next;
            if !work(self, key)? {
                break;
            }
            self.count_step()?;
        }
        Ok(())
    }
}
