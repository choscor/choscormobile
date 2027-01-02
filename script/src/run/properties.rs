use super::{Done, Engine, Known, Mistake, Thrown};
use crate::atoms::Atom;
use crate::code::{Cache, Site};
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::numbers;
use crate::object::Kind;
use crate::shape::Flags;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug)]
pub struct Own {
    pub value: Value,
    pub get: Value,
    pub set: Value,
    pub flags: Flags,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Found {
    pub value: Option<Value>,
    pub get: Option<Value>,
    pub set: Option<Value>,
    pub is_writable: Option<bool>,
    pub is_listed: Option<bool>,
    pub is_open: Option<bool>,
}

const MOST_GAP: usize = 1024;

impl Own {
    #[must_use]
    pub const fn plain(value: Value, flags: Flags) -> Self {
        Self {
            value,
            get: Value::Undefined,
            set: Value::Undefined,
            flags,
        }
    }

    #[must_use]
    pub const fn is_accessor(&self) -> bool {
        self.flags.has(Flags::ACCESSOR)
    }

    #[must_use]
    pub const fn found(&self) -> Found {
        let mut found = Found::plain(self.value, self.flags);
        if self.is_accessor() {
            found.value = None;
            found.is_writable = None;
            found.get = Some(self.get);
            found.set = Some(self.set);
        }
        found
    }
}

impl Found {
    #[must_use]
    pub const fn plain(value: Value, flags: Flags) -> Self {
        Self {
            value: Some(value),
            get: None,
            set: None,
            is_writable: Some(flags.has(Flags::WRITABLE)),
            is_listed: Some(flags.has(Flags::LISTED)),
            is_open: Some(flags.has(Flags::OPEN)),
        }
    }

    #[must_use]
    pub const fn is_accessor(&self) -> bool {
        self.get.is_some() || self.set.is_some()
    }

    const fn flags(&self, old: Flags) -> Flags {
        const fn pick(flags: Flags, one: Flags, wanted: Option<bool>) -> Flags {
            match wanted {
                Some(wanted) => flags.with(one, wanted),
                None => flags,
            }
        }
        let flags = pick(old, Flags::WRITABLE, self.is_writable);
        let flags = pick(flags, Flags::LISTED, self.is_listed);
        pick(flags, Flags::OPEN, self.is_open)
    }
}

impl Engine {
    pub fn new_object(&mut self) -> ObjectRef {
        let prototype = self.known(Known::Object);
        self.heap.plain(Some(prototype), Kind::Plain)
    }

    pub fn array(&mut self, values: Vec<Value>) -> Value {
        let prototype = self.known(Known::Array);
        let array = self.heap.plain(Some(prototype), Kind::Array);
        self.heap.count(values.capacity() * size_of::<Value>());
        let object = self.heap.object_mut(array);
        object.length = u32::try_from(values.len()).unwrap_or(u32::MAX);
        object.elements = values;
        Value::Object(array)
    }

    pub fn append(&mut self, array: ObjectRef, value: Value) {
        let object = self.heap.object_mut(array);
        let before = object.elements.capacity();
        object.elements.push(value);
        object.length = u32::try_from(object.elements.len()).unwrap_or(u32::MAX);
        let after = object.elements.capacity();
        self.heap.count((after - before) * size_of::<Value>());
    }

    pub(crate) fn wake_if_lazy(&mut self, object: ObjectRef) {
        if self.heap.object(object).is_lazy {
            self.wake(object);
        }
    }

    pub fn to_key(&mut self, value: Value) -> Done<Atom> {
        match value {
            Value::Symbol(atom) => Ok(atom),
            Value::Text(text) => Ok(self.heap.atom_of(text)),
            Value::Number(number) => {
                if let Some(atom) = numbers::to_index(number).and_then(Atom::of_index) {
                    return Ok(atom);
                }
                let letters = numbers::letters_of(number);
                Ok(self.heap.atoms.intern_letters(&letters))
            }
            Value::Object(_) => {
                let value = self.to_primitive(value, super::Hint::Text)?;
                self.to_key(value)
            }
            _ => {
                let text = self.to_text(value)?;
                Ok(self.heap.atom_of(text))
            }
        }
    }

    pub fn key_value(&mut self, key: Atom) -> Value {
        if self.heap.atoms.is_symbol(key) {
            Value::Symbol(key)
        } else {
            self.heap.atom_text(key)
        }
    }

    #[expect(clippy::option_option)]
    fn special(&mut self, object: ObjectRef, name: Atom) -> Option<Option<Own>> {
        let here = self.heap.object(object);
        match &here.kind {
            Kind::Array if name == names::LENGTH => {
                let flags = Flags::NONE.with(Flags::WRITABLE, !here.is_fixed);
                let length = Value::Number(here.length.into());
                Some(Some(Own::plain(length, flags)))
            }
            Kind::Text(text) => {
                let text = *text;
                if name == names::LENGTH {
                    let length = numbers::from_usize(self.heap.length(text));
                    return Some(Some(Own::plain(Value::Number(length), Flags::NONE)));
                }
                let index = name.index()? as usize;
                let unit = self.heap.letters(text).at(index)?;
                let value = self.heap.unit(unit);
                Some(Some(Own::plain(value, Flags::LISTED)))
            }
            Kind::View(_) => {
                let index = self.view_index(name)?;
                Some(
                    self.view_value(object, index)
                        .map(|value| Own::plain(value, Flags::ALL)),
                )
            }
            Kind::Module(module) => {
                let module = *module;
                if self.heap.atoms.is_symbol(name) {
                    return None;
                }
                let value = self.exported(module, name);
                let flags = Flags::WRITABLE.and(Flags::LISTED);
                Some(value.map(|value| Own::plain(value, flags)))
            }
            Kind::Named(..) if !self.heap.atoms.is_symbol(name) => {
                let value = (self.naming?.get)(self, object, name)?;
                Some(Some(Own::plain(value, Flags::ALL)))
            }
            _ => None,
        }
    }

    #[expect(clippy::option_option)]
    pub(crate) fn view_index(&self, name: Atom) -> Option<Option<usize>> {
        if let Some(index) = name.index() {
            return Some(Some(index as usize));
        }
        if self.heap.atoms.is_symbol(name) {
            return None;
        }
        let letters = self.heap.atoms.letters(name);
        let first = letters.at(0)?;
        if !(u16::from(b'0')..=u16::from(b'9')).contains(&first)
            && !matches!(first, 0x2D | 0x49 | 0x4E)
        {
            return None;
        }
        let number = numbers::from_letters(&letters);
        (letters == numbers::letters_of(number) || name == names::MINUS_ZERO).then_some(None)
    }

    pub fn own(&mut self, object: ObjectRef, name: Atom) -> Done<Option<Own>> {
        self.wake_if_lazy(object);
        if let Some(special) = self.special(object, name) {
            return Ok(special);
        }
        let here = self.heap.object(object);
        if let Kind::Proxy(_) = here.kind
            && !self.heap.atoms.is_private(name)
        {
            return self.deeper(|engine| engine.proxy_own(object, name));
        }
        if let Some(index) = name.index()
            && let Some(value) = here.elements.get(index as usize)
            && *value != Value::Hole
        {
            return Ok(Some(Own::plain(*value, Flags::ALL)));
        }
        let Some((slot, flags)) = self.heap.shapes.find(here.shape, name) else {
            return Ok(None);
        };
        let value = here.slots[slot as usize];
        if flags.has(Flags::ACCESSOR) {
            let (get, set) = self.accessor_parts(value);
            return Ok(Some(Own {
                value: Value::Undefined,
                get,
                set,
                flags,
            }));
        }
        Ok(Some(Own::plain(value, flags)))
    }

    #[must_use]
    pub fn slot_value(&self, object: ObjectRef, name: Atom) -> Option<Value> {
        self.own_data(object, name)
    }

    pub(crate) fn own_data(&self, object: ObjectRef, name: Atom) -> Option<Value> {
        let here = self.heap.object(object);
        let (slot, flags) = self.heap.shapes.find(here.shape, name)?;
        (!flags.has(Flags::ACCESSOR)).then(|| here.slots[slot as usize])
    }

    pub fn prototype(&mut self, object: ObjectRef) -> Done<Option<ObjectRef>> {
        let here = self.heap.object(object);
        if let Kind::Proxy(_) = here.kind {
            return self.deeper(|engine| engine.proxy_prototype(object));
        }
        Ok(self.heap.shapes.prototype(here.shape))
    }

    pub fn set_prototype(&mut self, object: ObjectRef, parent: Option<ObjectRef>) -> Done<bool> {
        if let Kind::Proxy(_) = self.heap.object(object).kind {
            return self.deeper(|engine| engine.proxy_set_prototype(object, parent));
        }
        self.wake_if_lazy(object);
        let here = self.heap.object(object);
        let old = self.heap.shapes.prototype(here.shape);
        if old == parent {
            return Ok(true);
        }
        if here.is_closed || object == self.known(Known::Object) {
            return Ok(false);
        }
        let mut above = parent;
        while let Some(next) = above {
            if next == object {
                return Ok(false);
            }
            let next = self.heap.object(next);
            if let Kind::Proxy(_) = next.kind {
                break;
            }
            above = self.heap.shapes.prototype(next.shape);
        }
        if let Some(parent) = parent {
            self.heap.object_mut(parent).is_prototype = true;
        }
        let shape = self.heap.object(object).shape;
        let shape = self.heap.shapes.with_prototype(shape, parent);
        self.heap.object_mut(object).shape = shape;
        self.heap.shapes.epoch += 1;
        Ok(true)
    }

    pub(crate) fn base_of(&mut self, value: Value) -> Done<ObjectRef> {
        let known = match value {
            Value::Object(object) => return Ok(object),
            Value::Text(_) => Known::Text,
            Value::Number(_) => Known::Number,
            Value::Bool(_) => Known::Bool,
            Value::Symbol(_) => Known::Symbol,
            Value::Big(_) => Known::Big,
            _ => return Err(self.mistake(Mistake::Type, "Cannot read properties of nothing")),
        };
        Ok(self.known(known))
    }

    pub(crate) fn nothing_has(&mut self, holder: Value, key: Value) -> Thrown {
        let what = if holder == Value::Null {
            "null"
        } else {
            "undefined"
        };
        let key = self.describe(key);
        let text = alloc::format!("Cannot read properties of {what} (reading '{key}')");
        self.mistake(Mistake::Type, &text)
    }

    pub fn get(&mut self, holder: Value, name: Atom) -> Done<Value> {
        if let Value::Text(text) = holder {
            if name == names::LENGTH {
                return Ok(Value::Number(numbers::from_usize(self.heap.length(text))));
            }
            if let Some(index) = name.index()
                && let Some(unit) = self.heap.letters(text).at(index as usize)
            {
                return Ok(self.heap.unit(unit));
            }
        }
        if holder.is_nothing() {
            let key = self.key_value(name);
            return Err(self.nothing_has(holder, key));
        }
        let base = self.base_of(holder)?;
        self.get_for(base, name, holder)
    }

    pub(crate) fn get_for(
        &mut self,
        object: ObjectRef,
        name: Atom,
        receiver: Value,
    ) -> Done<Value> {
        let mut next = Some(object);
        while let Some(object) = next {
            self.wake_if_lazy(object);
            let here = self.heap.object(object);
            if let Kind::Proxy(_) = here.kind {
                return self.deeper(|engine| engine.proxy_get(object, name, receiver));
            }
            let parent = self.heap.shapes.prototype(here.shape);
            let is_view = matches!(here.kind, Kind::View(_));
            if let Some(own) = self.own(object, name)? {
                return if own.is_accessor() {
                    self.call_getter(own.get, receiver)
                } else if own.value == Value::Hole {
                    Err(self.mistake(Mistake::Reference, "Cannot access it before initialization"))
                } else {
                    Ok(own.value)
                };
            }
            if is_view && self.view_index(name).is_some() {
                return Ok(Value::Undefined);
            }
            next = parent;
        }
        Ok(Value::Undefined)
    }

    fn call_getter(&mut self, getter: Value, receiver: Value) -> Done<Value> {
        if getter == Value::Undefined {
            return Ok(Value::Undefined);
        }
        self.call(getter, receiver, &[])
    }

    pub(crate) fn cached(&self, holder: Value, site: &Site) -> Option<Value> {
        let Value::Object(object) = holder else {
            return None;
        };
        let object = self.heap.object(object);
        match site.cache.get() {
            Cache::Own { shape, slot, sweep }
                if shape == object.shape && sweep == self.heap.shapes.sweeps =>
            {
                Some(object.slots[slot as usize])
            }
            _ => None,
        }
    }

    pub(crate) fn get_slowly(&mut self, holder: Value, site: &Site) -> Done<Value> {
        let name = site.name;
        if name.index().is_some() || holder.is_nothing() {
            return self.get(holder, name);
        }
        if let (Value::Text(text), names::LENGTH) = (holder, name) {
            return Ok(Value::Number(numbers::from_usize(self.heap.length(text))));
        }
        let base = self.base_of(holder)?;
        if matches!(holder, Value::Object(_)) {
            self.wake_if_lazy(base);
            let here = self.heap.object(base);
            if let (Kind::Array, names::LENGTH) = (&here.kind, name) {
                return Ok(Value::Number(here.length.into()));
            }
        }
        let first_shape = self.heap.object(base).shape;
        let may_cache = matches!(holder, Value::Object(_));
        let (epoch, sweep) = (self.heap.shapes.epoch, self.heap.shapes.sweeps);
        let mut next = Some(base);
        while let Some(object) = next {
            self.wake_if_lazy(object);
            let here = self.heap.object(object);
            if matches!(
                here.kind,
                Kind::Proxy(_) | Kind::View(_) | Kind::Text(_) | Kind::Module(_) | Kind::Named(..)
            ) || here.kind_is_array_length(name)
            {
                return self.get_for(object, name, holder);
            }
            if let Some((slot, flags)) = self.heap.shapes.find(here.shape, name) {
                let value = here.slots[slot as usize];
                if flags.has(Flags::ACCESSOR) {
                    let getter = self.accessor_parts(value).0;
                    return self.call_getter(getter, holder);
                }
                if object == base && may_cache {
                    site.cache.set(Cache::Own {
                        shape: here.shape,
                        slot,
                        sweep,
                    });
                } else if may_cache && !self.heap.shapes.is_own(first_shape) {
                    site.cache.set(Cache::Inherited {
                        shape: first_shape,
                        holder: object,
                        slot,
                        epoch,
                    });
                }
                return Ok(value);
            }
            next = self.heap.shapes.prototype(here.shape);
        }
        Ok(Value::Undefined)
    }

    pub fn item(&mut self, holder: Value, key: Value) -> Done<Value> {
        if let (Value::Text(text), Value::Number(number)) = (holder, key)
            && let Some(index) = numbers::to_index(number)
        {
            let unit = match self.heap.unit_at(text, index as usize) {
                Some(unit) => unit,
                None => self.heap.letters(text).at(index as usize),
            };
            if let Some(unit) = unit {
                return Ok(self.heap.unit(unit));
            }
        }
        if let (Value::Object(object), Value::Number(number)) = (holder, key)
            && let Some(index) = numbers::to_index(number)
            && matches!(self.heap.object(object).kind, Kind::View(_))
        {
            let value = self.view_value(object, Some(index as usize));
            return Ok(value.unwrap_or_default());
        }
        if holder.is_nothing() {
            return Err(self.nothing_has(holder, key));
        }
        let key = self.to_key(key)?;
        self.get(holder, key)
    }

    pub(crate) fn set_item(
        &mut self,
        holder: Value,
        key: Value,
        value: Value,
        is_strict: bool,
    ) -> Done<()> {
        if let (Value::Object(object), Value::Number(number)) = (holder, key)
            && let Some(index) = numbers::to_index(number)
        {
            let here = self.heap.object_mut(object);
            let index = index as usize;
            if let Some(slot) = here.elements.get_mut(index)
                && *slot != Value::Hole
            {
                *slot = value;
                return Ok(());
            }
            if matches!(here.kind, Kind::Array)
                && index == here.elements.len()
                && here.length as usize == index
                && !here.is_closed
                && !here.is_fixed
                && self.is_plain_array(object)
            {
                self.append(object, value);
                return Ok(());
            }
            if matches!(self.heap.object(object).kind, Kind::View(_)) {
                return self.set_view(object, Some(index), value);
            }
        }
        if holder.is_nothing() {
            return Err(self.cannot_set(holder, key));
        }
        let key = self.to_key(key)?;
        self.set_strictly(holder, key, value, is_strict)
    }

    pub(crate) fn is_plain_array(&self, array: ObjectRef) -> bool {
        let prototype = self.heap.shapes.prototype(self.heap.object(array).shape);
        prototype == Some(self.known(Known::Array))
            && self
                .heap
                .object(self.known(Known::Array))
                .elements
                .is_empty()
            && self
                .heap
                .object(self.known(Known::Object))
                .elements
                .is_empty()
    }

    fn cannot_set(&mut self, holder: Value, key: Value) -> Thrown {
        let what = if holder == Value::Null {
            "null"
        } else {
            "undefined"
        };
        let key = self.describe(key);
        let text = alloc::format!("Cannot set properties of {what} (setting '{key}')");
        self.mistake(Mistake::Type, &text)
    }

    pub(crate) fn set_strictly(
        &mut self,
        holder: Value,
        name: Atom,
        value: Value,
        is_strict: bool,
    ) -> Done<()> {
        if holder.is_nothing() {
            let key = self.key_value(name);
            return Err(self.cannot_set(holder, key));
        }
        let base = self.base_of(holder)?;
        if !self.set_for(base, name, value, holder)? && is_strict {
            let name = self.heap.atoms.letters(name).text();
            let text = alloc::format!("Cannot assign to read only property '{name}'");
            return Err(self.mistake(Mistake::Type, &text));
        }
        Ok(())
    }

    pub fn set(&mut self, holder: Value, name: Atom, value: Value) -> Done<()> {
        self.set_strictly(holder, name, value, true)
    }

    pub(crate) fn set_here(
        &mut self,
        holder: Value,
        site: &Site,
        value: Value,
        is_strict: bool,
    ) -> Done<()> {
        let Value::Object(object) = holder else {
            return self.set_strictly(holder, site.name, value, is_strict);
        };
        let here = self.heap.object_mut(object);
        let shape = here.shape;
        match site.cache.get() {
            Cache::Own {
                shape: known,
                slot,
                sweep,
            } if known == shape && sweep == self.heap.shapes.sweeps => {
                self.heap.object_mut(object).slots[slot as usize] = value;
                return Ok(());
            }
            Cache::Added {
                shape: known,
                next,
                epoch,
            } if known == shape
                && epoch == self.heap.shapes.epoch
                && !self.heap.object(object).is_closed =>
            {
                let here = self.heap.object_mut(object);
                here.shape = next;
                let before = here.slots.capacity();
                here.slots.push(value);
                let after = here.slots.capacity();
                self.heap.count((after - before) * size_of::<Value>());
                return Ok(());
            }
            _ => {}
        }
        let here = self.heap.object(object);
        let is_simple = !here.is_lazy && !here.is_prototype && site.name.index().is_none();
        self.set_strictly(holder, site.name, value, is_strict)?;
        if !is_simple {
            return Ok(());
        }
        let here = self.heap.object(object);
        if matches!(
            here.kind,
            Kind::Proxy(_)
                | Kind::View(_)
                | Kind::Text(_)
                | Kind::Array
                | Kind::Module(_)
                | Kind::Named(..)
        ) {
            return Ok(());
        }
        let Some((slot, flags)) = self.heap.shapes.find(here.shape, site.name) else {
            return Ok(());
        };
        if flags.has(Flags::ACCESSOR) || !flags.has(Flags::WRITABLE) {
            return Ok(());
        }
        if here.shape == shape {
            if self.heap.shapes.find(shape, site.name).is_some() {
                site.cache.set(Cache::Own {
                    shape,
                    slot,
                    sweep: self.heap.shapes.sweeps,
                });
            }
        } else if !self.heap.shapes.is_own(here.shape)
            && here.slots.len() == slot as usize + 1
            && self.heap.shapes.find(shape, site.name).is_none()
            && self.heap.shapes.with_known(shape, site.name, flags) == Some(here.shape)
        {
            site.cache.set(Cache::Added {
                shape,
                next: here.shape,
                epoch: self.heap.shapes.epoch,
            });
        }
        Ok(())
    }

    pub(crate) fn set_for(
        &mut self,
        object: ObjectRef,
        name: Atom,
        value: Value,
        receiver: Value,
    ) -> Done<bool> {
        let mut next = Some(object);
        while let Some(object) = next {
            self.wake_if_lazy(object);
            let here = self.heap.object(object);
            if let Kind::Proxy(_) = here.kind {
                return self.deeper(|engine| engine.proxy_set(object, name, value, receiver));
            }
            if let Kind::Module(_) = here.kind {
                return Ok(false);
            }
            if receiver == Value::Object(object) && self.set_named(object, name, value)? {
                return Ok(true);
            }
            let here = self.heap.object(object);
            if let Kind::View(_) = here.kind
                && let Some(index) = self.view_index(name)
            {
                if receiver == Value::Object(object) {
                    self.set_view(object, index, value)?;
                    return Ok(true);
                }
                if self.view_value(object, index).is_none() {
                    return Ok(true);
                }
            }
            let parent = self.heap.shapes.prototype(self.heap.object(object).shape);
            if let Some(own) = self.own(object, name)? {
                if own.is_accessor() {
                    if own.set == Value::Undefined {
                        return Ok(false);
                    }
                    self.call(own.set, receiver, &[value])?;
                    return Ok(true);
                }
                if !own.flags.has(Flags::WRITABLE) {
                    return Ok(false);
                }
                if receiver == Value::Object(object) {
                    return self.put_own(object, name, value);
                }
                break;
            }
            next = parent;
        }
        let Value::Object(receiver) = receiver else {
            return Ok(false);
        };
        if let Some(own) = self.own(receiver, name)? {
            if own.is_accessor() || !own.flags.has(Flags::WRITABLE) {
                return Ok(false);
            }
            let found = Found {
                value: Some(value),
                ..Found::default()
            };
            return self.define(receiver, name, &found);
        }
        self.define(receiver, name, &Found::plain(value, Flags::ALL))
    }

    fn put_own(&mut self, object: ObjectRef, name: Atom, value: Value) -> Done<bool> {
        if let (Kind::Array, names::LENGTH) = (&self.heap.object(object).kind, name) {
            return self.set_length(object, value);
        }
        let here = self.heap.object_mut(object);
        if let Some(index) = name.index()
            && let Some(slot) = here.elements.get_mut(index as usize)
            && *slot != Value::Hole
        {
            *slot = value;
            return Ok(true);
        }
        let shape = here.shape;
        if let Some((slot, _)) = self.heap.shapes.find(shape, name) {
            self.heap.object_mut(object).slots[slot as usize] = value;
        }
        Ok(true)
    }

    fn set_length(&mut self, array: ObjectRef, value: Value) -> Done<bool> {
        let number = self.to_number(value)?;
        let length = if number == 4_294_967_295.0 {
            Some(u32::MAX)
        } else {
            numbers::to_index(number)
        };
        let Some(length) = length else {
            return Err(self.mistake(Mistake::Range, "Invalid array length"));
        };
        if self.heap.object(array).is_fixed {
            return Ok(self.heap.object(array).length == length);
        }
        let old = self.heap.object(array).length;
        if length < old {
            let keys = self.heap.shapes.keys(self.heap.object(array).shape);
            let mut large: Vec<u32> = keys.iter().filter_map(|(key, _)| key.index()).collect();
            large.retain(|index| *index >= length);
            large.sort_unstable();
            for index in large.into_iter().rev() {
                let Some(name) = Atom::of_index(index) else {
                    continue;
                };
                if !self.delete(array, name)? {
                    self.heap.object_mut(array).length = index + 1;
                    return Ok(false);
                }
            }
        }
        let here = self.heap.object_mut(array);
        here.elements.truncate(length as usize);
        here.length = length;
        Ok(true)
    }

    pub(crate) fn define_here(&mut self, object: ObjectRef, site: &Site, value: Value) -> Done<()> {
        let here = self.heap.object(object);
        if let Cache::Added { shape, next, .. } = site.cache.get()
            && shape == here.shape
            && next.place() < usize::MAX
            && self.heap.shapes.with_known(shape, site.name, Flags::ALL) == Some(next)
            && !here.is_closed
        {
            let here = self.heap.object_mut(object);
            here.shape = next;
            here.slots.push(value);
            return Ok(());
        }
        let before = here.shape;
        self.define_or_throw(object, site.name, value, Flags::ALL)?;
        let after = self.heap.object(object).shape;
        if self.heap.shapes.with_known(before, site.name, Flags::ALL) == Some(after) {
            site.cache.set(Cache::Added {
                shape: before,
                next: after,
                epoch: 0,
            });
        }
        Ok(())
    }

    pub fn define_value(
        &mut self,
        object: ObjectRef,
        name: Atom,
        value: Value,
        flags: Flags,
    ) -> Done<bool> {
        self.define(object, name, &Found::plain(value, flags))
    }

    pub fn define_or_throw(
        &mut self,
        object: ObjectRef,
        name: Atom,
        value: Value,
        flags: Flags,
    ) -> Done<()> {
        if self.define_value(object, name, value, flags)? {
            return Ok(());
        }
        Err(self.cannot_define(name))
    }

    pub(crate) fn cannot_define(&mut self, name: Atom) -> Thrown {
        let name = self.heap.atoms.letters(name).text();
        let text = alloc::format!("Cannot define property {name}");
        self.mistake(Mistake::Type, &text)
    }

    pub fn define_accessor(
        &mut self,
        object: ObjectRef,
        name: Atom,
        get: Option<Value>,
        set: Option<Value>,
        flags: Flags,
    ) -> Done<()> {
        let found = Found {
            get,
            set,
            is_listed: Some(flags.has(Flags::LISTED)),
            is_open: Some(flags.has(Flags::OPEN)),
            ..Found::default()
        };
        if self.define(object, name, &found)? {
            return Ok(());
        }
        Err(self.cannot_define(name))
    }

    pub fn define(&mut self, object: ObjectRef, name: Atom, found: &Found) -> Done<bool> {
        self.wake_if_lazy(object);
        match &self.heap.object(object).kind {
            Kind::Proxy(_) if !self.heap.atoms.is_private(name) => {
                let found = *found;
                return self.deeper(|engine| engine.proxy_define(object, name, &found));
            }
            Kind::View(_) => {
                if let Some(index) = self.view_index(name) {
                    return self.define_in_view(object, index, found);
                }
            }
            Kind::Array if name == names::LENGTH => return self.define_length(object, found),
            _ => {}
        }
        if let Some(value) = found.value
            && self.set_named(object, name, value)?
        {
            return Ok(true);
        }
        let old = self.own(object, name)?;
        let here = self.heap.object(object);
        let Some(old) = old else {
            if here.is_closed {
                return Ok(false);
            }
            return Ok(self.add_own(object, name, found));
        };
        if !self.fits(&old, found) {
            return Ok(false);
        }
        self.change_own(object, name, &old, found);
        Ok(true)
    }

    fn set_named(&mut self, object: ObjectRef, name: Atom, value: Value) -> Done<bool> {
        if let Kind::Named(..) = self.heap.object(object).kind
            && !self.heap.atoms.is_symbol(name)
            && let Some(naming) = self.naming
        {
            return (naming.set)(self, object, name, value);
        }
        Ok(false)
    }

    fn define_length(&mut self, array: ObjectRef, found: &Found) -> Done<bool> {
        if found.is_accessor() || found.is_open == Some(true) || found.is_listed == Some(true) {
            return Ok(false);
        }
        if self.heap.object(array).is_fixed && found.is_writable == Some(true) {
            return Ok(false);
        }
        let is_set = match found.value {
            Some(value) => self.set_length(array, value)?,
            None => true,
        };
        if found.is_writable == Some(false) {
            self.heap.object_mut(array).is_fixed = true;
        }
        Ok(is_set)
    }

    fn add_own(&mut self, object: ObjectRef, name: Atom, found: &Found) -> bool {
        let flags = found.flags(Flags::NONE);
        if let Some(index) = name.index() {
            let here = self.heap.object_mut(object);
            let is_array = matches!(here.kind, Kind::Array);
            if is_array && here.is_fixed && index >= here.length {
                return false;
            }
            let place = index as usize;
            let is_near = place <= here.elements.len().saturating_mul(2) + MOST_GAP;
            if is_array {
                here.length = here.length.max(index + 1);
            }
            if flags == Flags::ALL && !found.is_accessor() && is_near {
                let before = here.elements.capacity();
                if here.elements.len() <= place {
                    here.elements.resize(place + 1, Value::Hole);
                }
                here.elements[place] = found.value.unwrap_or_default();
                let after = here.elements.capacity();
                self.heap.count((after - before) * size_of::<Value>());
                return true;
            }
        }
        if found.is_accessor() {
            let pair = self.accessor(found.get.unwrap_or_default(), found.set.unwrap_or_default());
            let flags = flags.with(Flags::WRITABLE, false).and(Flags::ACCESSOR);
            self.heap.add_slot(object, name, pair, flags);
        } else {
            let value = found.value.unwrap_or_default();
            self.heap.add_slot(object, name, value, flags);
        }
        true
    }

    fn change_own(&mut self, object: ObjectRef, name: Atom, old: &Own, found: &Found) {
        let base = old.flags.with(Flags::ACCESSOR, false);
        let (value, flags) = if found.is_accessor()
            || old.is_accessor() && found.value.is_none() && found.is_writable.is_none()
        {
            let pair = self.accessor(found.get.unwrap_or(old.get), found.set.unwrap_or(old.set));
            let flags = found.flags(base).with(Flags::WRITABLE, false);
            (pair, flags.and(Flags::ACCESSOR))
        } else {
            (found.value.unwrap_or(old.value), found.flags(base))
        };
        if let Some(index) = name.index() {
            let here = self.heap.object_mut(object);
            if let Some(slot) = here.elements.get_mut(index as usize)
                && *slot != Value::Hole
            {
                if flags == Flags::ALL {
                    *slot = value;
                    return;
                }
                *slot = Value::Hole;
                self.heap.add_slot(object, name, value, flags);
                return;
            }
        }
        let shape = self.heap.object(object).shape;
        let Some((slot, known)) = self.heap.shapes.find(shape, name) else {
            return;
        };
        if known != flags {
            let shape = self.heap.shapes.with_flags(shape, slot, flags);
            self.heap.object_mut(object).shape = shape;
            self.heap.shapes.epoch += 1;
        }
        self.heap.object_mut(object).slots[slot as usize] = value;
    }

    pub fn delete(&mut self, object: ObjectRef, name: Atom) -> Done<bool> {
        if let Kind::Proxy(_) = self.heap.object(object).kind {
            return self.deeper(|engine| engine.proxy_delete(object, name));
        }
        if let Kind::Named(..) = self.heap.object(object).kind
            && !self.heap.atoms.is_symbol(name)
            && let Some(naming) = self.naming
            && (naming.delete)(self, object, name)
        {
            return Ok(true);
        }
        let Some(own) = self.own(object, name)? else {
            return Ok(true);
        };
        let is_view = matches!(self.heap.object(object).kind, Kind::View(_));
        if !own.flags.has(Flags::OPEN) || is_view && name.index().is_some() {
            return Ok(false);
        }
        let here = self.heap.object_mut(object);
        if let Some(index) = name.index()
            && let Some(slot) = here.elements.get_mut(index as usize)
            && *slot != Value::Hole
        {
            *slot = Value::Hole;
            if !matches!(here.kind, Kind::Array) {
                while here.elements.last() == Some(&Value::Hole) {
                    here.elements.pop();
                }
            }
            return Ok(true);
        }
        let shape = here.shape;
        if let Some((slot, _)) = self.heap.shapes.find(shape, name) {
            let shape = self.heap.shapes.without(shape, slot);
            let here = self.heap.object_mut(object);
            here.shape = shape;
            here.slots.remove(slot as usize);
            self.heap.shapes.epoch += 1;
        }
        Ok(true)
    }

    pub fn has(&mut self, object: ObjectRef, name: Atom) -> Done<bool> {
        let mut next = Some(object);
        while let Some(object) = next {
            let here = self.heap.object(object);
            if let Kind::Proxy(_) = here.kind {
                return self.deeper(|engine| engine.proxy_has(object, name));
            }
            let parent = self.heap.shapes.prototype(here.shape);
            let is_view = matches!(here.kind, Kind::View(_));
            if self.own(object, name)?.is_some() {
                return Ok(true);
            }
            if is_view && self.view_index(name).is_some() {
                return Ok(false);
            }
            next = parent;
        }
        Ok(false)
    }

    pub fn own_keys(&mut self, object: ObjectRef) -> Done<Vec<Atom>> {
        self.wake_if_lazy(object);
        if let Kind::Proxy(_) = self.heap.object(object).kind {
            return self.deeper(|engine| engine.proxy_keys(object));
        }
        let mut indexes: Vec<u32> = Vec::new();
        let (mut texts, mut symbols) = (Vec::new(), Vec::new());
        if let Kind::Named(..) = self.heap.object(object).kind
            && let Some(naming) = self.naming
        {
            for name in (naming.names)(self, object) {
                match name.index() {
                    Some(index) => indexes.push(index),
                    None => texts.push(name),
                }
            }
        }
        let here = self.heap.object(object);
        let count = match &here.kind {
            Kind::Text(text) => self.heap.length(*text),
            Kind::View(_) => self.view_length(object).unwrap_or(0),
            Kind::Module(module) => return Ok(self.exported_names(*module)),
            _ => 0,
        };
        indexes.extend(0..u32::try_from(count).unwrap_or(0));
        for (index, value) in (0..).zip(&here.elements) {
            if *value != Value::Hole {
                indexes.push(index);
            }
        }
        if matches!(here.kind, Kind::Array | Kind::Text(_)) {
            texts.push(names::LENGTH);
        }
        for (name, _) in self.heap.shapes.keys(here.shape) {
            if let Some(index) = name.index() {
                indexes.push(index);
            } else if !self.heap.atoms.is_symbol(name) {
                texts.push(name);
            } else if !self.heap.atoms.is_private(name) {
                symbols.push(name);
            }
        }
        if !indexes.is_sorted() {
            indexes.sort_unstable();
        }
        let mut all: Vec<Atom> = indexes.into_iter().filter_map(Atom::of_index).collect();
        all.append(&mut texts);
        all.append(&mut symbols);
        Ok(all)
    }

    pub(crate) fn copy_all(
        &mut self,
        object: ObjectRef,
        source: Value,
        without: &[Atom],
    ) -> Done<()> {
        if source.is_nothing() {
            return Ok(());
        }
        let source = self.to_object(source)?;
        for name in self.own_keys(source)? {
            if without.contains(&name) {
                continue;
            }
            let Some(own) = self.own(source, name)? else {
                continue;
            };
            if own.flags.has(Flags::LISTED) {
                let value = if own.is_accessor() {
                    self.call_getter(own.get, Value::Object(source))?
                } else if matches!(self.heap.object(source).kind, Kind::Proxy(_)) {
                    self.get(Value::Object(source), name)?
                } else {
                    own.value
                };
                self.define_value(object, name, value, Flags::ALL)?;
            }
        }
        Ok(())
    }

    pub fn close_object(&mut self, object: ObjectRef) -> Done<bool> {
        if let Kind::Proxy(_) = self.heap.object(object).kind {
            return self.deeper(|engine| engine.proxy_close(object));
        }
        self.wake_if_lazy(object);
        self.heap.object_mut(object).is_closed = true;
        Ok(true)
    }

    pub fn is_open(&mut self, object: ObjectRef) -> Done<bool> {
        if let Kind::Proxy(_) = self.heap.object(object).kind {
            return self.deeper(|engine| engine.proxy_is_open(object));
        }
        Ok(!self.heap.object(object).is_closed)
    }

    pub(crate) fn fits(&mut self, old: &Own, found: &Found) -> bool {
        if old.flags.has(Flags::OPEN) {
            return true;
        }
        if found.is_open == Some(true)
            || found
                .is_listed
                .is_some_and(|is_listed| is_listed != old.flags.has(Flags::LISTED))
        {
            return false;
        }
        let is_data = found.value.is_some() || found.is_writable.is_some();
        if !is_data && !found.is_accessor() {
            return true;
        }
        if found.is_accessor() != old.is_accessor() {
            return false;
        }
        if old.is_accessor() {
            return found.get.is_none_or(|get| get == old.get)
                && found.set.is_none_or(|set| set == old.set);
        }
        if old.flags.has(Flags::WRITABLE) {
            return true;
        }
        found.is_writable != Some(true)
            && found
                .value
                .is_none_or(|value| self.is_same_value(value, old.value))
    }
}
