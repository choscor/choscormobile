use super::steps::Here;
use super::{
    Call, Done, Engine, Frame, Known, MOST_FRAMES, MOST_VALUES, Mistake, Native, Outcome, Thrown,
};
use crate::atoms::Atom;
use crate::code::{Code, Kind as CodeKind, Source};
use crate::heap::{CellRef, ObjectRef, Value};
use crate::names;
use crate::object::{Closure, Kind, Object};
use crate::shape::Flags;
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

const NATIVE_STEPS: u64 = 10;

impl Engine {
    pub(crate) fn closure(&mut self, here: &Here, place: u32) -> Value {
        let code = here.code.inner[place as usize].clone();
        let captures: Rc<[CellRef]> = code
            .sources
            .iter()
            .map(|source| match source {
                Source::Captured(place) => {
                    self.frames[self.frames.len() - 1].captures[*place as usize]
                }
                Source::Local(slot) => {
                    let place = here.base + *slot as usize;
                    if let Value::Cell(cell) = self.stack[place] {
                        cell
                    } else {
                        let cell = self.heap.cell(self.stack[place]);
                        self.stack[place] = Value::Cell(cell);
                        cell
                    }
                }
            })
            .collect();
        Value::Object(self.closure_of(&code, captures, None))
    }

    pub(crate) fn closure_of(
        &mut self,
        code: &Rc<Code>,
        captures: Rc<[CellRef]>,
        home: Option<ObjectRef>,
    ) -> ObjectRef {
        let known = match (code.traits.is_async, code.traits.is_generator) {
            (false, false) => Known::Function,
            (true, false) => Known::AsyncFunction,
            (false, true) => Known::GeneratorFunction,
            (true, true) => Known::AsyncGeneratorFunction,
        };
        let prototype = self.known(known);
        let closure = Closure {
            code: code.clone(),
            captures,
            home,
            fields: None,
        };
        let function = self
            .heap
            .plain(Some(prototype), Kind::Function(Box::new(closure)));
        self.heap.count(64);
        self.heap.object_mut(function).is_lazy = true;
        function
    }

    pub fn native(&mut self, native: &'static Native, values: &[Value]) -> ObjectRef {
        let prototype = self.known(Known::Function);
        let kind = Kind::Native(native, values.into());
        let function = self.heap.plain(Some(prototype), kind);
        self.heap.object_mut(function).is_lazy = true;
        function
    }

    pub(crate) fn wake(&mut self, function: ObjectRef) {
        self.heap.object_mut(function).is_lazy = false;
        let (name, length, prototype) = match &self.heap.object(function).kind {
            Kind::Function(closure) => {
                let code = &closure.code;
                let prototype = match code.kind {
                    _ if code.traits.is_generator => Some(if code.traits.is_async {
                        Known::AsyncGenerator
                    } else {
                        Known::Generator
                    }),
                    CodeKind::Plain if !code.traits.is_async => Some(Known::Object),
                    _ => None,
                };
                let name = code.name.unwrap_or(names::EMPTY);
                (name, code.length, prototype)
            }
            Kind::Native(native, _) => {
                let (name, length) = (native.name, native.length);
                (self.heap.atoms.intern(name), length, None)
            }
            _ => return,
        };
        let length = Value::Number(length.into());
        let open = Flags::OPEN;
        self.heap.add_slot(function, names::LENGTH, length, open);
        let name = self.name_text(name);
        self.heap.add_slot(function, names::NAME, name, open);
        if let Some(known) = prototype {
            let parent = self.known(known);
            let object = self.heap.plain(Some(parent), Kind::Plain);
            if known == Known::Object {
                let own = Value::Object(function);
                let hidden = Flags::HIDDEN;
                self.heap.add_slot(object, names::CONSTRUCTOR, own, hidden);
            }
            let object = Value::Object(object);
            let flags = Flags::WRITABLE;
            self.heap
                .add_slot(function, names::PROTOTYPE, object, flags);
        }
    }

    pub(crate) fn name_text(&mut self, name: Atom) -> Value {
        if self.heap.atoms.is_symbol(name) {
            let letters = self.heap.atoms.letters(name);
            if letters.is_empty() {
                return self.heap.atom_text(names::EMPTY);
            }
            let text = letters.text();
            if text.starts_with('#') {
                return self.heap.str(&text);
            }
            return self.heap.str(&alloc::format!("[{text}]"));
        }
        self.heap.atom_text(name)
    }

    pub(crate) fn spread(&mut self, values: Value) -> usize {
        let Value::Object(array) = values else {
            return 0;
        };
        let elements = &self.heap.object(array).elements;
        let values = elements.iter().map(|value| match value {
            Value::Hole => Value::Undefined,
            value => *value,
        });
        self.stack.extend(values);
        elements.len()
    }

    pub(crate) fn call_here(&mut self, count: usize, here: &mut Here) -> Done<()> {
        let start = self.stack.len() - count;
        let function = self.stack[start - 2];
        if let Value::Object(object) = function
            && let Kind::Function(closure) = &self.heap.object(object).kind
            && !closure.code.traits.is_async
            && !closure.code.traits.is_generator
            && !closure.code.traits.is_class
        {
            let (code, captures) = (closure.code.clone(), closure.captures.clone());
            let this = self.stack[start - 1];
            self.enter(object, code, captures, this, None, (count, 2))?;
            *here = self.here(here.kept);
            return Ok(());
        }
        let value = self.call_values(function, self.stack[start - 1], count)?;
        self.stack.truncate(start - 2);
        self.push(value);
        Ok(())
    }

    fn enter(
        &mut self,
        function: ObjectRef,
        code: Rc<Code>,
        captures: Rc<[CellRef]>,
        mut this: Value,
        new_target: Option<ObjectRef>,
        (count, below): (usize, usize),
    ) -> Done<()> {
        if self.frames.len() >= MOST_FRAMES || self.stack.len() >= MOST_VALUES {
            return Err(self.too_deep());
        }
        if code.traits.uses_this && !code.traits.is_strict && !matches!(this, Value::Object(_)) {
            this = match this {
                Value::Undefined | Value::Null => Value::Object(self.global),
                Value::Hole => this,
                _ => Value::Object(self.to_object(this)?),
            };
        }
        let base = self.stack.len() - count;
        let arguments = if code.traits.keeps_arguments {
            let all = self.stack[base..].to_vec();
            self.array(all).object()
        } else {
            None
        };
        let wanted = code.parameters as usize;
        self.stack.resize(base + wanted, Value::Undefined);
        let whole = base + code.locals as usize;
        self.stack
            .resize(whole.max(base + wanted), Value::Undefined);
        self.frames.push(Frame {
            code,
            captures,
            function,
            this,
            new_target,
            arguments,
            at: 0,
            base,
            below,
        });
        Ok(())
    }

    pub fn call(&mut self, function: Value, this: Value, values: &[Value]) -> Done<Value> {
        let start = self.stack.len();
        self.stack.push(function);
        self.stack.push(this);
        self.stack.extend_from_slice(values);
        let result = self.call_values(function, this, values.len());
        self.stack.truncate(start);
        result
    }

    fn call_values(&mut self, function: Value, this: Value, count: usize) -> Done<Value> {
        let start = self.stack.len() - count;
        let Value::Object(object) = function else {
            return Err(self.not_callable(function));
        };
        let result = match &self.heap.object(object).kind {
            Kind::Function(closure) => {
                let (code, captures) = (closure.code.clone(), closure.captures.clone());
                if code.traits.is_class {
                    let text = "Class constructor cannot be invoked without 'new'";
                    return Err(self.mistake(Mistake::Type, text));
                }
                let is_lazy = code.traits.is_generator || code.traits.is_async;
                let floor = self.frames.len();
                self.enter(object, code, captures, this, None, (count, 0))?;
                if is_lazy {
                    self.start_generator(object)?
                } else {
                    self.finish_call(floor)?
                }
            }
            Kind::Native(native, _) => {
                let call = Call {
                    this,
                    new_target: None,
                    function: object,
                    start,
                    count,
                };
                self.call_native(native, &call)?
            }
            Kind::Bound(bound) => {
                let (target, this) = (Value::Object(bound.target), bound.this);
                let mut values = bound.values.clone();
                values.extend_from_slice(&self.stack[start..]);
                return self.deeper(|engine| engine.call(target, this, &values));
            }
            Kind::Proxy(_) if self.is_callable(function) => {
                let values = self.stack[start..].to_vec();
                return self.deeper(|engine| engine.proxy_call(object, this, &values));
            }
            _ => return Err(self.not_callable(function)),
        };
        self.stack.truncate(start);
        self.stack.resize(start + count, Value::Undefined);
        Ok(result)
    }

    pub(crate) fn deeper<T>(&mut self, work: impl FnOnce(&mut Self) -> Done<T>) -> Done<T> {
        if self.depth >= super::DEEPEST {
            return Err(self.too_deep());
        }
        self.depth += 1;
        let result = work(self);
        self.depth -= 1;
        result
    }

    fn call_native(&mut self, native: &'static Native, call: &Call) -> Done<Value> {
        self.spend(NATIVE_STEPS);
        let kept = self.heap.kept.len();
        let result = self.deeper(|engine| (native.call)(engine, call));
        self.heap.kept.truncate(kept);
        match result {
            Ok(value) | Err(Thrown::Value(value)) => self.heap.kept.push(value),
            _ => {}
        }
        if self.has_errands
            && let Some(run) = self.run_errands
        {
            self.deeper(run)?;
        }
        result
    }

    fn finish_call(&mut self, floor: usize) -> Done<Value> {
        match self.run(floor)? {
            Outcome::Finished(value) | Outcome::Yielded(value) | Outcome::Waiting(value) => {
                Ok(value)
            }
        }
    }

    #[must_use]
    pub fn is_callable(&self, value: Value) -> bool {
        let Value::Object(object) = value else {
            return false;
        };
        match &self.heap.object(object).kind {
            Kind::Function(_) | Kind::Native(..) | Kind::Bound(_) => true,
            Kind::Proxy(pair) => pair.2,
            _ => false,
        }
    }

    #[must_use]
    pub fn is_constructor(&self, value: Value) -> bool {
        let Value::Object(mut object) = value else {
            return false;
        };
        loop {
            match &self.heap.object(object).kind {
                Kind::Function(closure) => return closure.code.is_constructor(),
                Kind::Native(native, _) => return native.makes,
                Kind::Bound(bound) => object = bound.target,
                Kind::Proxy(pair) => match pair.0 {
                    Some(target) => object = target,
                    None => return pair.2,
                },
                _ => return false,
            }
        }
    }

    pub(crate) fn new_here(&mut self, count: usize, here: &mut Here) -> Done<()> {
        let start = self.stack.len() - count;
        let class = self.stack[start - 1];
        if let Value::Object(object) = class
            && let Kind::Function(closure) = &self.heap.object(object).kind
            && matches!(closure.code.kind, CodeKind::Plain | CodeKind::Constructor)
            && closure.code.is_constructor()
        {
            let (code, captures) = (closure.code.clone(), closure.captures.clone());
            let has_fields = closure.fields.is_some();
            let this = self.fresh_this(object)?;
            if has_fields {
                self.init_fields(class, this)?;
            }
            self.enter(object, code, captures, this, Some(object), (count, 1))?;
            *here = self.here(here.kept);
            return Ok(());
        }
        let Value::Object(object) = class else {
            return Err(self.not_a_constructor(class));
        };
        if !self.is_constructor(class) {
            return Err(self.not_a_constructor(class));
        }
        let value = self.construct_values(object, object, count)?;
        self.stack.truncate(start - 1);
        self.push(value);
        Ok(())
    }

    fn fresh_this(&mut self, new_target: ObjectRef) -> Done<Value> {
        let prototype = self.prototype_of(new_target, Known::Object)?;
        let object = self.heap.plain(Some(prototype), Kind::Plain);
        Ok(Value::Object(object))
    }

    pub fn prototype_of(&mut self, new_target: ObjectRef, other: Known) -> Done<ObjectRef> {
        let prototype = self.get(Value::Object(new_target), names::PROTOTYPE)?;
        Ok(prototype.object().unwrap_or_else(|| self.known(other)))
    }

    pub fn construct(
        &mut self,
        class: ObjectRef,
        new_target: ObjectRef,
        values: &[Value],
    ) -> Done<Value> {
        let start = self.stack.len();
        self.stack.push(Value::Object(class));
        self.stack.extend_from_slice(values);
        let result = self.construct_values(class, new_target, values.len());
        self.stack.truncate(start);
        result
    }

    fn construct_values(
        &mut self,
        class: ObjectRef,
        new_target: ObjectRef,
        count: usize,
    ) -> Done<Value> {
        let start = self.stack.len() - count;
        match &self.heap.object(class).kind {
            Kind::Function(closure) => {
                let (code, captures) = (closure.code.clone(), closure.captures.clone());
                let this = if code.kind == CodeKind::ChildConstructor {
                    Value::Hole
                } else {
                    let this = self.fresh_this(new_target)?;
                    self.init_fields(Value::Object(class), this)?;
                    this
                };
                let floor = self.frames.len();
                let sizes = (count, 0);
                self.enter(class, code, captures, this, Some(new_target), sizes)?;
                self.finish_call(floor)
            }
            Kind::Native(native, _) => {
                let call = Call {
                    this: Value::Undefined,
                    new_target: Some(new_target),
                    function: class,
                    start,
                    count,
                };
                self.call_native(native, &call)
            }
            Kind::Bound(bound) => {
                let target = bound.target;
                let mut values = bound.values.clone();
                values.extend_from_slice(&self.stack[start..]);
                let new_target = if new_target == class {
                    target
                } else {
                    new_target
                };
                self.deeper(|engine| engine.construct(target, new_target, &values))
            }
            Kind::Proxy(_) => {
                let values = self.stack[start..].to_vec();
                self.deeper(|engine| engine.proxy_construct(class, new_target, &values))
            }
            _ => Err(self.not_a_constructor(Value::Object(class))),
        }
    }

    pub(crate) fn call_parent(&mut self) -> Done<Value> {
        let (own, new_target, values) = (self.below(2), self.below(1), self.top());
        let (Value::Object(own), Value::Object(new_target)) = (own, new_target) else {
            return Err(self.mistake(Mistake::Syntax, "'super' keyword unexpected here"));
        };
        let parent = self.prototype(own)?;
        let parent = parent.map_or(Value::Null, Value::Object);
        if !self.is_constructor(parent) {
            let text = "Super constructor is not a constructor";
            return Err(self.mistake(Mistake::Type, text));
        }
        let Value::Object(parent) = parent else {
            return Ok(Value::Undefined);
        };
        let values: Vec<Value> = match values {
            Value::Object(values) => {
                let values = self.heap.object(values).elements.iter();
                let plain = values.map(|value| match value {
                    Value::Hole => Value::Undefined,
                    value => *value,
                });
                plain.collect()
            }
            _ => Vec::new(),
        };
        self.construct(parent, new_target, &values)
    }

    pub(crate) fn init_fields(&mut self, function: Value, this: Value) -> Done<()> {
        let Value::Object(function) = function else {
            return Ok(());
        };
        let fields = match &self.heap.object(function).kind {
            Kind::Function(closure) => closure.fields,
            _ => None,
        };
        if let Some(fields) = fields {
            self.call(Value::Object(fields), this, &[])?;
        }
        Ok(())
    }

    pub(crate) fn child_result(&mut self) -> Done<Value> {
        let (value, this) = (self.below(1), self.top());
        if let Value::Object(_) = value {
            return Ok(value);
        }
        if value != Value::Undefined {
            let text = "Derived constructors may only return object or undefined";
            return Err(self.mistake(Mistake::Type, text));
        }
        if this == Value::Hole {
            let text = "Must call super constructor in derived class before returning from it";
            return Err(self.mistake(Mistake::Reference, text));
        }
        Ok(this)
    }

    pub(crate) fn arguments_object(&mut self) -> Value {
        let frame = &self.frames[self.frames.len() - 1];
        let (is_strict, function) = (frame.code.traits.is_strict, frame.function);
        let values = frame
            .arguments
            .map_or_else(Vec::new, |all| self.heap.object(all).elements.clone());
        let count = crate::numbers::from_usize(values.len());
        let prototype = self.known(Known::Object);
        let object = self.heap.plain(Some(prototype), Kind::Arguments);
        self.heap.object_mut(object).elements = values;
        let hidden = Flags::HIDDEN;
        self.heap
            .add_slot(object, names::LENGTH, Value::Number(count), hidden);
        let values = Value::Object(self.known(Known::ArrayValues));
        self.heap.add_slot(object, names::ITERATOR, values, hidden);
        if is_strict {
            let thrower = Value::Object(self.known(Known::ThrowTypeError));
            let pair = self.accessor(thrower, thrower);
            self.heap
                .add_slot(object, names::CALLEE, pair, Flags::ACCESSOR);
        } else {
            let function = Value::Object(function);
            self.heap.add_slot(object, names::CALLEE, function, hidden);
        }
        Value::Object(object)
    }

    pub fn accessor(&mut self, get: Value, set: Value) -> Value {
        let shape = self.heap.shapes.root(None);
        let pair = Object::new(shape, Kind::Accessor { get, set });
        Value::Object(self.heap.add(pair))
    }
}
