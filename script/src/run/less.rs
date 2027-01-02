use super::steps::Here;
use super::{Done, Engine, Known, Mistake, Thrown};
use crate::atoms::Atom;
use crate::code::Op;
use crate::heap::{CellRef, ObjectRef, Value};
use crate::names;
use crate::object::Kind;
use crate::shape::Flags;
use alloc::vec::Vec;

impl Engine {
    pub(crate) fn less_common(&mut self, here: &mut Here, op: Op) -> Done<()> {
        match op {
            Op::Nothing | Op::Jump(_) | Op::JumpIf(_) | Op::JumpUnless(_) => {}
            Op::Undefined => self.push(Value::Undefined),
            Op::Null => self.push(Value::Null),
            Op::True => self.push(Value::Bool(true)),
            Op::False => self.push(Value::Bool(false)),
            Op::Hole => self.push(Value::Hole),
            Op::Number(place) => self.push(Value::Number(here.code.numbers[place as usize])),
            Op::Big(digits) => {
                let letters = self.heap.atoms.letters(digits);
                let value = crate::big::Big::from_literal(&letters);
                let value = self.heap.big(value);
                self.push(value);
            }
            Op::Double => self.push(self.top()),
            Op::DoubleTwo => {
                let (one, two) = (self.below(1), self.top());
                self.stack.extend([one, two]);
            }
            Op::Sink(count) => {
                let count = count as usize + 1;
                let start = self.stack.len() - count;
                self.stack[start..].rotate_left(1);
            }
            Op::JumpIfKeep(target) | Op::JumpUnlessKeep(target) => {
                let jumps = self.is_true(self.top()) == matches!(op, Op::JumpIfKeep(_));
                self.jump_or_pop(here, jumps, target);
            }
            Op::JumpIfPresent(target) => {
                self.jump_or_pop(here, !self.top().is_nothing(), target);
            }
            Op::JumpIfDefined(target) => {
                self.jump_or_pop(here, self.top() != Value::Undefined, target);
            }
            Op::JumpIfAbsent(target) => {
                if self.top().is_nothing() {
                    self.pop();
                    here.at = target as usize;
                }
            }
            Op::JumpIfNoMethod(target) => {
                if self.below(1).is_nothing() {
                    self.pop();
                    self.pop();
                    here.at = target as usize;
                }
            }
            Op::JumpIfHole(target) => {
                if self.top() == Value::Hole {
                    here.at = target as usize;
                }
            }
            Op::Throw => return Err(Thrown::Value(self.pop())),
            Op::Rethrow => {
                let way = self.pop();
                let value = self.pop();
                return Err(if way == Value::Bool(true) {
                    Thrown::Return(value)
                } else {
                    Thrown::Value(value)
                });
            }
            _ => return self.variables(here, op),
        }
        Ok(())
    }

    fn jump_or_pop(&mut self, here: &mut Here, jumps: bool, target: u32) {
        if jumps {
            here.at = target as usize;
        } else {
            self.pop();
        }
    }

    fn cell_at(&mut self, place: usize) -> CellRef {
        if let Value::Cell(cell) = self.stack[place] {
            return cell;
        }
        let cell = self.heap.cell(self.stack[place]);
        self.stack[place] = Value::Cell(cell);
        cell
    }

    fn own_capture(&self, place: u32) -> CellRef {
        self.frames[self.frames.len() - 1].captures[place as usize]
    }

    fn variables(&mut self, here: &mut Here, op: Op) -> Done<()> {
        let place = |slot: u32| here.base + slot as usize;
        match op {
            Op::KeepLocal(slot) => self.stack[place(slot)] = self.top(),
            Op::ClearLocal(slot) => self.stack[place(slot)] = Value::Hole,
            Op::LocalChecked(slot) => {
                let value = self.stack[place(slot)];
                if value == Value::Hole {
                    return Err(self.too_early(here));
                }
                self.push(value);
            }
            Op::CheckLocal(slot) => {
                if self.stack[place(slot)] == Value::Hole {
                    return Err(self.too_early(here));
                }
            }
            Op::NewCell(slot) => {
                self.stack[place(slot)] = Value::Cell(self.heap.cell(Value::Hole));
            }
            Op::Wrap(slot) => {
                let cell = self.heap.cell(self.stack[place(slot)]);
                self.stack[place(slot)] = Value::Cell(cell);
            }
            Op::Renew(slot) => {
                let old = self.cell_at(place(slot));
                let value = self.heap.in_cell(old);
                self.stack[place(slot)] = Value::Cell(self.heap.cell(value));
            }
            Op::CellChecked(slot) => {
                let cell = self.cell_at(place(slot));
                let value = self.heap.in_cell(cell);
                if value == Value::Hole {
                    return Err(self.too_early(here));
                }
                self.push(value);
            }
            Op::SetCell(slot) | Op::SetCellChecked(slot) => {
                let cell = self.cell_at(place(slot));
                if matches!(op, Op::SetCellChecked(_)) && self.heap.in_cell(cell) == Value::Hole {
                    return Err(self.too_early(here));
                }
                let value = self.pop();
                self.heap.set_cell(cell, value);
            }
            Op::CapturedRaw(slot) => {
                let value = self.heap.in_cell(self.own_capture(slot));
                self.push(value);
            }
            Op::SetCaptured(slot) | Op::InitCaptured(slot) => {
                let cell = self.own_capture(slot);
                if matches!(op, Op::SetCaptured(_)) && self.heap.in_cell(cell) == Value::Hole {
                    return Err(self.too_early(here));
                }
                let value = self.pop();
                self.heap.set_cell(cell, value);
            }
            Op::RefuseSecond => {
                if self.pop() != Value::Hole {
                    let text = "Super constructor may only be called once";
                    return Err(self.mistake(Mistake::Reference, text));
                }
            }
            Op::RefuseConstant(name) => {
                let name = self.heap.atoms.letters(name).text();
                let text = alloc::format!("Assignment to constant variable '{name}'");
                return Err(self.mistake(Mistake::Type, &text));
            }
            _ => return self.globals(here, op),
        }
        Ok(())
    }

    fn globals(&mut self, here: &mut Here, op: Op) -> Done<()> {
        match op {
            Op::Global(site) | Op::GlobalType(site) => {
                let name = here.code.sites[site as usize].name;
                if let Some((cell, _)) = self.lexical.get(&name) {
                    let value = self.heap.in_cell(*cell);
                    if value == Value::Hole {
                        return Err(self.too_early(here));
                    }
                    self.push(value);
                    return Ok(());
                }
                let site = &here.code.sites[site as usize];
                let global = Value::Object(self.global);
                if let Some(value) = self.cached(global, site) {
                    self.push(value);
                    return Ok(());
                }
                if !self.has(self.global, name)? {
                    if matches!(op, Op::GlobalType(_)) {
                        self.push(Value::Undefined);
                        return Ok(());
                    }
                    let name = self.heap.atoms.letters(name).text();
                    let text = alloc::format!("{name} is not defined");
                    return Err(self.mistake(Mistake::Reference, &text));
                }
                let value = self.get_slowly(global, site)?;
                self.push(value);
            }
            Op::SetGlobal(site) | Op::InitGlobal(site) => {
                let name = here.code.sites[site as usize].name;
                let value = self.top();
                if let Some((cell, is_constant)) = self.lexical.get(&name).copied() {
                    if matches!(op, Op::SetGlobal(_)) {
                        if self.heap.in_cell(cell) == Value::Hole {
                            return Err(self.too_early(here));
                        }
                        if is_constant {
                            let text = "Assignment to constant variable";
                            return Err(self.mistake(Mistake::Type, text));
                        }
                    }
                    self.heap.set_cell(cell, value);
                } else {
                    let is_strict = here.code.traits.is_strict;
                    if is_strict && !self.has(self.global, name)? {
                        let name = self.heap.atoms.letters(name).text();
                        let text = alloc::format!("{name} is not defined");
                        return Err(self.mistake(Mistake::Reference, &text));
                    }
                    let global = Value::Object(self.global);
                    self.set_strictly(global, name, value, is_strict)?;
                }
                self.pop();
            }
            Op::DeclareVar(name) => {
                if self.own(self.global, name)?.is_none() {
                    let flags = Flags::WRITABLE.and(Flags::LISTED);
                    self.define_value(self.global, name, Value::Undefined, flags)?;
                }
            }
            Op::DeclareFunction(name) => {
                let value = self.top();
                self.declare_function(name, value)?;
                self.pop();
            }
            Op::DeclareLet(name) | Op::DeclareConstant(name) => {
                let cell = self.heap.cell(Value::Hole);
                let is_constant = matches!(op, Op::DeclareConstant(_));
                self.lexical.insert(name, (cell, is_constant));
            }
            Op::DeleteGlobal(names::HOME) => {
                return Err(self.mistake(Mistake::Reference, "Unsupported reference to 'super'"));
            }
            Op::DeleteGlobal(name) => {
                let is_gone =
                    !self.lexical.contains_key(&name) && self.delete(self.global, name)?;
                self.push(Value::Bool(is_gone));
            }
            _ => return self.members(here, op),
        }
        Ok(())
    }

    fn declare_function(&mut self, name: Atom, value: Value) -> Done<()> {
        let old = self.own(self.global, name)?;
        if old.is_none_or(|old| old.flags.has(Flags::OPEN)) {
            let flags = Flags::WRITABLE.and(Flags::LISTED);
            self.define_value(self.global, name, value, flags)?;
            return Ok(());
        }
        self.set_strictly(Value::Object(self.global), name, value, true)
    }

    fn members(&mut self, here: &mut Here, op: Op) -> Done<()> {
        match op {
            Op::Set(site) => {
                let (holder, value) = (self.below(1), self.top());
                let site = &here.code.sites[site as usize];
                self.set_here(holder, site, value, here.code.traits.is_strict)?;
                self.replace(2, value);
            }
            Op::GetItemKeep => {
                let (holder, key) = (self.below(1), self.top());
                if holder.is_nothing() {
                    return Err(self.nothing_has(holder, key));
                }
                let key = self.to_key(key)?;
                let value = self.get(holder, key)?;
                let key = self.key_value(key);
                self.replace(1, key);
                self.push(value);
            }
            Op::SetItem => {
                let (holder, key, value) = (self.below(2), self.below(1), self.top());
                self.set_item(holder, key, value, here.code.traits.is_strict)?;
                self.replace(3, value);
            }
            Op::Delete => {
                let (holder, key) = (self.below(1), self.top());
                let object = self.to_object(holder)?;
                let key = self.to_key(key)?;
                let is_gone = self.delete(object, key)?;
                if !is_gone && here.code.traits.is_strict {
                    let key = self.heap.atoms.letters(key).text();
                    let text = alloc::format!("Cannot delete property '{key}'");
                    return Err(self.mistake(Mistake::Type, &text));
                }
                self.replace(2, Value::Bool(is_gone));
            }
            Op::GetPrivate | Op::GetPrivateKeep => {
                let (holder, key) = (self.below(1), self.top());
                let value = self.private(holder, key)?;
                if op == Op::GetPrivate {
                    self.replace(2, value);
                } else {
                    self.push(value);
                }
            }
            Op::SetPrivate => {
                let (holder, key, value) = (self.below(2), self.below(1), self.top());
                self.set_private(holder, key, value)?;
                self.replace(3, value);
            }
            Op::HasPrivate => {
                let (holder, key) = (self.below(1), self.top());
                let Value::Object(object) = holder else {
                    let text = "Cannot use 'in' operator to search for a private field here";
                    return Err(self.mistake(Mistake::Type, text));
                };
                let has = self.private_slot(object, key).is_some();
                self.replace(2, Value::Bool(has));
            }
            Op::DefinePrivate | Op::PrivateMethod(_) => {
                let (holder, key, value) = (self.below(2), self.below(1), self.top());
                let flags = match op {
                    Op::PrivateMethod(flags) => Some(flags),
                    _ => None,
                };
                self.define_private(holder, key, value, flags)?;
                self.replace(2, Value::Undefined);
                self.pop();
            }
            Op::GetParent | Op::GetParentKeep => {
                let (this, home, key) = (self.below(2), self.below(1), self.top());
                let key = self.to_key(key)?;
                let value = self.parent_value(this, home, key)?;
                if op == Op::GetParent {
                    self.replace(3, value);
                } else {
                    self.push(value);
                }
            }
            Op::SetParent => {
                let (this, home) = (self.below(3), self.below(2));
                let (key, value) = (self.below(1), self.top());
                self.set_parent(this, home, key, value)?;
                self.replace(4, value);
            }
            _ => return self.builders(here, op),
        }
        Ok(())
    }

    fn builders(&mut self, here: &mut Here, op: Op) -> Done<()> {
        match op {
            Op::NewObject => {
                let object = self.new_object();
                self.push(Value::Object(object));
            }
            Op::NewArray(count) => {
                let start = self.stack.len() - count as usize;
                let values = self.stack.split_off(start);
                let array = self.array(values);
                self.push(array);
            }
            Op::Append | Op::AppendGap => {
                let value = if op == Op::Append {
                    self.pop()
                } else {
                    Value::Hole
                };
                if let Value::Object(array) = self.top() {
                    self.append(array, value);
                }
            }
            Op::AppendAll => {
                let value = self.top();
                let Value::Object(array) = self.below(1) else {
                    return Ok(());
                };
                self.each(value, |engine, value| {
                    engine.append(array, value);
                    Ok(true)
                })?;
                self.pop();
            }
            Op::Define(site) => {
                let (holder, value) = (self.below(1), self.top());
                let site = &here.code.sites[site as usize];
                if let Value::Object(object) = holder {
                    self.define_here(object, site, value)?;
                }
                self.pop();
            }
            Op::DefineItem => {
                let (holder, key, value) = (self.below(2), self.below(1), self.top());
                let key = self.to_key(key)?;
                if let Value::Object(object) = holder {
                    self.define_or_throw(object, key, value, Flags::ALL)?;
                }
                self.pop();
                self.pop();
            }
            Op::DefineMethod(flags) => {
                self.define_method(flags)?;
            }
            Op::SetPrototype => {
                let value = self.pop();
                if let (Value::Object(object), Value::Object(_) | Value::Null) = (self.top(), value)
                {
                    self.set_prototype(object, value.object())?;
                }
            }
            Op::CopyAll => {
                let value = self.top();
                if let Value::Object(object) = self.below(1) {
                    self.copy_all(object, value, &[])?;
                }
                self.pop();
            }
            Op::CopyRest(count) => {
                let start = self.stack.len() - count as usize;
                let mut names = Vec::new();
                for place in start..self.stack.len() {
                    names.push(self.to_key(self.stack[place])?);
                }
                let source = self.stack[start - 1];
                let object = self.new_object();
                self.copy_all(object, source, &names)?;
                self.replace(count as usize + 1, Value::Object(object));
            }
            Op::NameBy(flags) => self.name_by(flags)?,
            Op::ToKey => {
                let key = self.to_key(self.top())?;
                let key = self.key_value(key);
                self.replace(1, key);
            }
            _ => return self.single_values(here, op),
        }
        Ok(())
    }

    fn single_values(&mut self, here: &mut Here, op: Op) -> Done<()> {
        let value = match op {
            Op::Minus | Op::BitNot | Op::Up | Op::Down => self.change_sign(op, self.top())?,
            Op::ToNumber => Value::Number(self.to_number(self.top())?),
            Op::ToNumeric => self.to_numeric(self.top())?,
            Op::Not => Value::Bool(!self.is_true(self.top())),
            Op::TypeOf => {
                let name = self.type_of(self.top());
                self.heap.atom_text(name)
            }
            Op::ToText => {
                let value = self.top();
                if matches!(value, Value::Symbol(_)) {
                    let text = "Cannot convert a Symbol value to a string";
                    return Err(self.mistake(Mistake::Type, text));
                }
                Value::Text(self.to_text(value)?)
            }
            Op::NeedObject => {
                if self.top().is_nothing() {
                    let text = "Cannot destructure undefined or null";
                    return Err(self.mistake(Mistake::Type, text));
                }
                return Ok(());
            }
            Op::WithObject => Value::Object(self.to_object(self.top())?),
            Op::Holding(name) => {
                let Value::Object(object) = self.top() else {
                    return Ok(());
                };
                if self.is_held(object, name)? {
                    return Ok(());
                }
                Value::Undefined
            }
            _ => return self.pairs(here, op),
        };
        self.replace(1, value);
        Ok(())
    }

    fn is_held(&mut self, object: ObjectRef, name: Atom) -> Done<bool> {
        if !self.has(object, name)? {
            return Ok(false);
        }
        let hidden = self.get(Value::Object(object), names::UNSCOPABLES)?;
        if !matches!(hidden, Value::Object(_)) {
            return Ok(true);
        }
        let is_hidden = self.get(hidden, name)?;
        Ok(!self.is_true(is_hidden))
    }

    fn pairs(&mut self, here: &mut Here, op: Op) -> Done<()> {
        let value = match op {
            Op::Rest
            | Op::Power
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::ShiftLeft
            | Op::ShiftRight
            | Op::ShiftRightPlain => self.calculate(op, self.below(1), self.top())?,
            Op::Equal => Value::Bool(self.are_alike(self.below(1), self.top())?),
            Op::NotEqual => Value::Bool(!self.are_alike(self.below(1), self.top())?),
            Op::In => {
                let (key, holder) = (self.below(1), self.top());
                let Value::Object(object) = holder else {
                    let text = "Cannot use 'in' operator to search for a key in a plain value";
                    return Err(self.mistake(Mistake::Type, text));
                };
                let key = self.to_key(key)?;
                Value::Bool(self.has(object, key)?)
            }
            Op::InstanceOf => Value::Bool(self.is_instance(self.below(1), self.top())?),
            _ => return self.specials(here, op),
        };
        self.replace(2, value);
        Ok(())
    }

    fn specials(&mut self, here: &mut Here, op: Op) -> Done<()> {
        let frame = &self.frames[self.frames.len() - 1];
        let value = match op {
            Op::This => frame.this,
            Op::NewTarget => frame.new_target.map_or(Value::Undefined, Value::Object),
            Op::OwnFunction => Value::Object(frame.function),
            Op::Home => match &self.heap.object(frame.function).kind {
                Kind::Function(closure) => closure.home.map_or(Value::Undefined, Value::Object),
                _ => Value::Undefined,
            },
            Op::Arguments => self.arguments_object(),
            Op::RestArguments(from) => {
                let all = frame.arguments;
                let rest = all.map_or_else(Vec::new, |all| {
                    let all = &self.heap.object(all).elements;
                    all.get(from as usize..).unwrap_or_default().to_vec()
                });
                self.array(rest)
            }
            Op::Closure(place) => self.closure(here, place),
            Op::NewPrivate(name) => {
                let name = self.heap.atoms.letters(name);
                Value::Symbol(self.heap.atoms.symbol(name, true))
            }
            Op::Template(place) => self.template_object(here, place)?,
            Op::Pattern(place) => {
                let (body, flags) = here.code.patterns[place as usize];
                let known = self.known(Known::Pattern);
                self.pattern_from(body, flags, known)?
            }
            Op::Concat(count) => {
                let start = self.stack.len() - count as usize;
                let value = self.concat(start)?;
                self.stack.truncate(start);
                value
            }
            _ => return self.calls_and_walks(here, op),
        };
        self.push(value);
        Ok(())
    }

    fn calls_and_walks(&mut self, here: &mut Here, op: Op) -> Done<()> {
        match op {
            Op::CallAll => {
                let values = self.pop();
                let count = self.spread(values);
                self.call_here(count, here)?;
            }
            Op::New(count) => self.new_here(count as usize, here)?,
            Op::NewAll => {
                let values = self.pop();
                let count = self.spread(values);
                self.new_here(count, here)?;
            }
            Op::CallParent => {
                let value = self.call_parent()?;
                self.replace(3, value);
            }
            Op::InitFields => {
                let function = self.top();
                let this = self.below(1);
                self.init_fields(function, this)?;
                self.pop();
            }
            Op::Class(place) => self.class(here, place)?,
            Op::SetFields => {
                let fields = self.pop();
                if let (Value::Object(class), Value::Object(fields)) = (self.top(), fields) {
                    let home = match self.get(Value::Object(class), names::PROTOTYPE)? {
                        Value::Object(home) => Some(home),
                        _ => None,
                    };
                    self.set_home(fields, home);
                    if let Kind::Function(closure) = &mut self.heap.object_mut(class).kind {
                        closure.fields = Some(fields);
                    }
                }
            }
            Op::SetHome => {
                if let (Value::Object(home), Value::Object(function)) = (self.below(1), self.top())
                {
                    self.set_home(function, Some(home));
                }
            }
            Op::SetHomeOf => {
                let function = self.pop();
                self.pop();
                if let (Value::Object(home), Value::Object(function)) = (self.top(), function) {
                    self.set_home(function, Some(home));
                }
                self.push(function);
            }
            Op::ModuleAbout => {
                let value = self.module_about(&here.code);
                self.push(value);
            }
            Op::Import => {
                let value = self.import_later(here)?;
                self.replace(1, value);
            }
            _ => return self.walks(here, op),
        }
        Ok(())
    }

    fn template_object(&mut self, here: &Here, place: u32) -> Done<Value> {
        let template = &here.code.templates[place as usize];
        if let Some(made) = template.made.get() {
            return Ok(Value::Object(made));
        }
        let cooked = template.cooked.iter();
        let cooked = cooked
            .map(|atom| atom.map_or(Value::Undefined, |atom| self.heap.atom_text(atom)))
            .collect();
        let raw = template.raw.iter();
        let raw = raw.map(|atom| self.heap.atom_text(*atom)).collect();
        let (cooked, raw) = (self.array(cooked), self.array(raw));
        let (Value::Object(object), Value::Object(list)) = (cooked, raw) else {
            return Ok(cooked);
        };
        self.freeze(list)?;
        self.heap.add_slot(object, names::RAW, raw, Flags::NONE);
        self.freeze(object)?;
        template.made.set(Some(object));
        self.templates.push(object);
        Ok(cooked)
    }
}
