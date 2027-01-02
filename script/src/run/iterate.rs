use super::steps::Here;
use super::{Done, Engine, Known, Mistake, Thrown};
use crate::atoms::Atom;
use crate::code::Op;
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::object::{Kind, Walk, Walked};
use crate::shape::Flags;
use alloc::boxed::Box;
use alloc::vec::Vec;

impl Engine {
    pub fn walk(&mut self, known: Known, walk: Walk) -> Value {
        let prototype = self.known(known);
        Value::Object(self.heap.plain(Some(prototype), Kind::Walk(Box::new(walk))))
    }

    pub fn iterator_of(&mut self, value: Value) -> Done<(Value, Value)> {
        let method = self.get(value, names::ITERATOR)?;
        self.iterator_by(value, method)
    }

    pub fn iterator_by(&mut self, value: Value, method: Value) -> Done<(Value, Value)> {
        if !self.is_callable(method) {
            let what = self.describe(value);
            let text = alloc::format!("{what} is not iterable");
            return Err(self.mistake(Mistake::Type, &text));
        }
        let iterator = self.call(method, value, &[])?;
        self.with_next(iterator)
    }

    pub fn with_next(&mut self, iterator: Value) -> Done<(Value, Value)> {
        if !matches!(iterator, Value::Object(_)) {
            let text = "Result of the Symbol.iterator method is not an object";
            return Err(self.mistake(Mistake::Type, text));
        }
        let next = self.get(iterator, names::NEXT)?;
        Ok((iterator, next))
    }

    pub fn step_of(&mut self, iterator: Value, next: Value) -> Done<Option<Value>> {
        if let Value::Object(object) = iterator
            && let Kind::Walk(walk) = &self.heap.object(object).kind
            && let Walk::Array { .. } = **walk
            && next == Value::Object(self.known(Known::ArrayNext))
        {
            return self.array_step(object);
        }
        let result = self.call(next, iterator, &[])?;
        self.unpack(result)
    }

    pub fn unpack(&mut self, result: Value) -> Done<Option<Value>> {
        if !matches!(result, Value::Object(_)) {
            let text = "Iterator result is not an object";
            return Err(self.mistake(Mistake::Type, text));
        }
        let done = self.get(result, names::DONE)?;
        if self.is_true(done) {
            return Ok(None);
        }
        self.get(result, names::VALUE).map(Some)
    }

    pub fn array_step(&mut self, iterator: ObjectRef) -> Done<Option<Value>> {
        let Kind::Walk(walk) = &mut self.heap.object_mut(iterator).kind else {
            return Ok(None);
        };
        let Walk::Array {
            holder,
            place,
            what,
        } = &mut **walk
        else {
            return Ok(None);
        };
        let (source, at, what) = (*holder, *place, *what);
        let Value::Object(object) = source else {
            return Ok(None);
        };
        *place += 1;
        let length = if let Kind::View(_) = self.heap.object(object).kind {
            if let Some(length) = self.view_length(object) {
                length
            } else {
                let text = "The typed array's buffer is detached";
                return Err(self.mistake(Mistake::Type, text));
            }
        } else {
            crate::numbers::to_usize(self.length_of(object)?)
        };
        if at >= length {
            if let Kind::Walk(walk) = &mut self.heap.object_mut(iterator).kind
                && let Walk::Array { holder, .. } = &mut **walk
            {
                *holder = Value::Undefined;
            }
            return Ok(None);
        }
        let number = Value::Number(crate::numbers::from_usize(at));
        if what == Walked::Keys {
            return Ok(Some(number));
        }
        let value = match self.heap.object(object).elements.get(at) {
            Some(value) if *value != Value::Hole => *value,
            _ => self.item(source, number)?,
        };
        if what == Walked::Values {
            return Ok(Some(value));
        }
        Ok(Some(self.array(Vec::from([number, value]))))
    }

    pub fn close_iterator(&mut self, iterator: Value) -> Done<()> {
        let method = self.get(iterator, names::RETURN)?;
        if method.is_nothing() {
            return Ok(());
        }
        let result = self.call(method, iterator, &[])?;
        if matches!(result, Value::Object(_)) {
            return Ok(());
        }
        Err(self.mistake(Mistake::Type, "Iterator result is not an object"))
    }

    pub fn close_after(&mut self, iterator: Value, thrown: Thrown) -> Thrown {
        if let Thrown::Value(value) = thrown {
            self.heap.kept.push(value);
            if let Err(stop @ Thrown::Stop(_)) = self.close_iterator(iterator) {
                return stop;
            }
        }
        thrown
    }

    pub fn each(
        &mut self,
        value: Value,
        mut work: impl FnMut(&mut Self, Value) -> Done<bool>,
    ) -> Done<()> {
        let (iterator, next) = self.iterator_of(value)?;
        self.each_of(iterator, next, &mut work)
    }

    pub fn each_of(
        &mut self,
        iterator: Value,
        next: Value,
        work: &mut dyn FnMut(&mut Self, Value) -> Done<bool>,
    ) -> Done<()> {
        loop {
            let kept = self.heap.kept.len();
            let Some(value) = self.step_of(iterator, next)? else {
                return Ok(());
            };
            match work(self, value) {
                Ok(true) => self.heap.kept.truncate(kept),
                Ok(false) => return self.close_iterator(iterator),
                Err(thrown) => return Err(self.close_after(iterator, thrown)),
            }
            self.count_step()?;
        }
    }

    pub fn count_step(&mut self) -> Done<()> {
        self.steps = self.steps.wrapping_sub(1);
        if self.steps == 0 {
            return Err(Thrown::Stop(super::Stop::TooSlow));
        }
        if self.heap.wants_sweep() {
            self.sweep();
        }
        if self.heap.is_full() {
            return Err(Thrown::Stop(super::Stop::TooBig));
        }
        Ok(())
    }

    pub fn result(&mut self, value: Value, is_done: bool) -> Value {
        let object = self.new_object();
        self.heap.add_slot(object, names::VALUE, value, Flags::ALL);
        let done = Value::Bool(is_done);
        self.heap.add_slot(object, names::DONE, done, Flags::ALL);
        Value::Object(object)
    }

    fn start_walk(&mut self, slot: usize, pair: (Value, Value)) {
        self.stack[slot] = pair.0;
        self.stack[slot + 1] = pair.1;
        self.stack[slot + 2] = Value::Bool(false);
    }

    fn next_in(&mut self, slot: usize) -> Done<Option<Value>> {
        if self.stack[slot + 2] == Value::Bool(true) {
            return Ok(None);
        }
        let (iterator, next) = (self.stack[slot], self.stack[slot + 1]);
        self.stack[slot + 2] = Value::Bool(true);
        let value = self.step_of(iterator, next)?;
        self.stack[slot + 2] = Value::Bool(value.is_none());
        Ok(value)
    }

    fn is_over(&mut self, slot: usize) -> bool {
        let old = core::mem::replace(&mut self.stack[slot + 2], Value::Bool(true));
        old != Value::Bool(false)
    }

    pub(crate) fn walks(&mut self, here: &mut Here, op: Op) -> Done<()> {
        let place = |slot: u32| here.base + slot as usize;
        match op {
            Op::Iterate(slot) => {
                let pair = self.iterator_of(self.top())?;
                self.pop();
                self.start_walk(place(slot), pair);
            }
            Op::IterateAsync(slot) => {
                let pair = self.async_iterator(self.top())?;
                self.pop();
                self.start_walk(place(slot), pair);
            }
            Op::Next(slot) => {
                let value = self.next_in(place(slot))?;
                self.push(value.unwrap_or(Value::Hole));
            }
            Op::NextOrNothing(slot) => {
                let value = self.next_in(place(slot))?;
                self.push(value.unwrap_or_default());
            }
            Op::RestOf(slot) => {
                let array = self.array(Vec::new());
                self.push(array);
                while let Some(value) = self.next_in(place(slot))? {
                    if let Value::Object(array) = array {
                        self.append(array, value);
                    }
                    self.count_step()?;
                }
            }
            Op::NextAsync(slot) => {
                let slot = place(slot);
                let (iterator, next) = (self.stack[slot], self.stack[slot + 1]);
                self.stack[slot + 2] = Value::Bool(true);
                let value = self.call(next, iterator, &[])?;
                self.push(value);
            }
            Op::Unpack(slot) => {
                let value = self.unpack(self.top())?;
                self.stack[place(slot) + 2] = Value::Bool(value.is_none());
                self.replace(1, value.unwrap_or(Value::Hole));
            }
            Op::Close(slot) => {
                if !self.is_over(place(slot)) {
                    self.close_iterator(self.stack[place(slot)])?;
                }
            }
            Op::CloseQuietly(slot) => {
                if !self.is_over(place(slot)) {
                    let is_return = self.top() == Value::Bool(true);
                    let result = self.close_iterator(self.stack[place(slot)]);
                    if is_return || matches!(result, Err(Thrown::Stop(_))) {
                        result?;
                    }
                }
            }
            Op::CloseAsync(slot) => {
                let mut value = Value::Hole;
                if !self.is_over(place(slot)) {
                    let iterator = self.stack[place(slot)];
                    let method = self.get(iterator, names::RETURN)?;
                    if !method.is_nothing() {
                        value = self.call(method, iterator, &[])?;
                    }
                }
                self.push(value);
            }
            Op::CheckClosed => {
                let value = self.pop();
                if !matches!(value, Value::Object(_) | Value::Hole) {
                    let text = "Iterator result is not an object";
                    return Err(self.mistake(Mistake::Type, text));
                }
            }
            Op::Keys(slot) => {
                let value = self.top();
                let walk = self.names_of(value)?;
                self.pop();
                self.start_walk(place(slot), (walk, Value::Undefined));
            }
            Op::NextKey(slot) => {
                let value = self.next_name(self.stack[place(slot)])?;
                self.push(value.unwrap_or(Value::Hole));
            }
            _ => {}
        }
        Ok(())
    }

    fn names_of(&mut self, value: Value) -> Done<Value> {
        if value.is_nothing() {
            return Ok(Value::Undefined);
        }
        let object = self.to_object(value)?;
        let mut all: Vec<Atom> = Vec::new();
        let mut seen: Vec<Atom> = Vec::new();
        let mut next = Some(object);
        while let Some(here) = next {
            let parent = self.prototype(here)?;
            let keys = self.own_keys(here)?;
            let is_first = here == object;
            if is_first || !keys.is_empty() {
                for name in keys {
                    if self.heap.atoms.is_symbol(name) {
                        continue;
                    }
                    let is_known = !is_first && seen.contains(&name);
                    if is_known {
                        continue;
                    }
                    let Some(own) = self.own(here, name)? else {
                        continue;
                    };
                    if parent.is_some() {
                        seen.push(name);
                    }
                    if own.flags.has(Flags::LISTED) {
                        all.push(name);
                    }
                }
            }
            next = parent;
        }
        let walk = Walk::Names {
            holder: object,
            names: all,
            place: 0,
        };
        Ok(self.walk(Known::NamesIterator, walk))
    }

    fn next_name(&mut self, walk: Value) -> Done<Option<Value>> {
        let Value::Object(walk) = walk else {
            return Ok(None);
        };
        loop {
            let Kind::Walk(walk) = &mut self.heap.object_mut(walk).kind else {
                return Ok(None);
            };
            let Walk::Names {
                holder,
                names,
                place,
            } = &mut **walk
            else {
                return Ok(None);
            };
            let Some(name) = names.get(*place).copied() else {
                return Ok(None);
            };
            *place += 1;
            let holder = *holder;
            if self.has(holder, name)? {
                return Ok(Some(self.heap.atom_text(name)));
            }
        }
    }
}
