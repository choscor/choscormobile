use super::{Compiler, Layer, Place, Result, count};
use crate::atoms::Atom;
use crate::code::{Handler, Op};
use crate::lexer::Sign;
use crate::tree::{Id, Node, Property};
use alloc::vec::Vec;

impl Compiler<'_> {
    pub(super) fn inside(&self, mut id: Id) -> Id {
        while let Node::Parens(inner) = *self.tree.node(id) {
            id = inner;
        }
        id
    }

    pub(super) fn assign(&mut self, target: Id, value: Id, is_used: bool) -> Result<()> {
        let plain = self.inside(target);
        let place = self.place;
        match *self.tree.node(plain) {
            Node::Name(name) => {
                let given = (plain == target).then_some(name);
                let holder = self.holder_of(name);
                self.named_value(value, given)?;
                if is_used {
                    self.emit(Op::Double);
                }
                self.place = place;
                self.note();
                self.store_in(holder, name);
                return Ok(());
            }
            Node::Array(_) | Node::Object(_) => {
                self.value(value)?;
                if is_used {
                    self.emit(Op::Double);
                }
                return self.spread_out(plain, false);
            }
            _ => {}
        }
        self.reference(plain)?;
        self.value(value)?;
        self.place = place;
        self.note();
        self.put(plain);
        if !is_used {
            self.emit(Op::Pop);
        }
        Ok(())
    }

    fn reference(&mut self, target: Id) -> Result<()> {
        match *self.tree.node(target) {
            Node::Member(holder, _) => self.value(holder),
            Node::Item(holder, key) => {
                self.value(holder)?;
                self.value(key)
            }
            Node::Private(holder, name) => {
                self.value(holder)?;
                self.load(name);
                Ok(())
            }
            _ => self.parent_key(target),
        }
    }

    fn put(&mut self, target: Id) {
        let op = match *self.tree.node(target) {
            Node::Member(_, name) => Op::Set(self.site(name)),
            Node::Item(..) => Op::SetItem,
            Node::Private(..) => Op::SetPrivate,
            _ => Op::SetParent,
        };
        self.emit(op);
    }

    fn read_kept(&mut self, target: Id) -> Result<()> {
        self.reference(target)?;
        let op = match *self.tree.node(target) {
            Node::Member(_, name) => Op::GetKeep(self.site(name)),
            Node::Item(..) => Op::GetItemKeep,
            Node::Private(..) => Op::GetPrivateKeep,
            _ => Op::GetParentKeep,
        };
        self.emit(op);
        Ok(())
    }

    pub(super) fn assign_by(&mut self, sign: Sign, target: Id, value: Id) -> Result<()> {
        let plain = self.inside(target);
        let place = self.place;
        let name = match *self.tree.node(plain) {
            Node::Name(name) => Some(name),
            _ => None,
        };
        let holder = name.and_then(|name| self.holder_of(name));
        if let Some(name) = name {
            self.load_from(holder, name, false);
        } else {
            self.read_kept(plain)?;
        }
        let skip: Option<fn(u32) -> Op> = match sign {
            Sign::And => Some(Op::JumpUnlessKeep),
            Sign::Or => Some(Op::JumpIfKeep),
            Sign::Otherwise => Some(Op::JumpIfPresent),
            _ => None,
        };
        let Some(skip) = skip else {
            self.value(value)?;
            self.place = place;
            self.note();
            self.apply(sign);
            if let Some(name) = name {
                self.emit(Op::Double);
                self.store_in(holder, name);
            } else {
                self.put(plain);
            }
            return Ok(());
        };
        let (short, end) = (self.label(), self.label());
        let before = self.height;
        self.jump(skip, short);
        self.named_value(value, name.filter(|_| plain == target))?;
        self.place = place;
        self.note();
        if let Some(name) = name {
            self.emit(Op::Double);
            self.store_in(holder, name);
            self.here(short);
            return Ok(());
        }
        self.put(plain);
        let after = self.height;
        self.jump(Op::Jump, end);
        self.here(short);
        self.height = before;
        let extra = before - after;
        for _ in 0..extra {
            self.emit(Op::Swap);
            self.emit(Op::Pop);
        }
        self.here(end);
        Ok(())
    }

    pub(super) fn change(
        &mut self,
        target: Id,
        is_up: bool,
        is_first: bool,
        is_used: bool,
    ) -> Result<()> {
        let plain = self.inside(target);
        let step = if is_up { Op::Up } else { Op::Down };
        if let Node::Name(name) = *self.tree.node(plain) {
            let found = self.find(name);
            let is_open = !matches!(
                found.declared,
                Some(
                    crate::tree::Declared::Constant
                        | crate::tree::Declared::Import
                        | crate::tree::Declared::OwnName
                )
            );
            let holder = self.holder_of(name);
            if let (Place::Local(slot), false, false, true, None) =
                (found.place, found.needs_check, is_used, is_open, holder)
            {
                self.emit(Op::StepLocal(slot, is_up));
                return Ok(());
            }
            self.load_from(holder, name, false);
            if is_used && !is_first {
                self.emit(Op::ToNumeric);
                self.emit(Op::Double);
            }
            self.emit(step);
            if is_used && is_first {
                self.emit(Op::Double);
            }
            self.store_in(holder, name);
            return Ok(());
        }
        self.read_kept(plain)?;
        if !is_used || is_first {
            self.emit(step);
            self.put(plain);
            if !is_used {
                self.emit(Op::Pop);
            }
            return Ok(());
        }
        let old = self.slot();
        self.emit(Op::ToNumeric);
        self.emit(Op::KeepLocal(old));
        self.emit(step);
        self.put(plain);
        self.emit(Op::Pop);
        self.emit(Op::Local(old));
        self.release(old);
        Ok(())
    }

    pub(super) fn bind(&mut self, target: Id) -> Result<()> {
        if let Node::Name(name) = *self.tree.node(target) {
            self.init(name);
            return Ok(());
        }
        self.spread_out(target, true)
    }

    pub(super) fn give(&mut self, target: Id, is_new: bool) -> Result<()> {
        if let Node::Assign(target, other) = *self.tree.node(target) {
            self.default_value(target, other)?;
            return self.give(target, is_new);
        }
        let plain = self.inside(target);
        match *self.tree.node(plain) {
            Node::Name(_) if is_new => self.bind(plain),
            Node::Name(name) => {
                self.mark(plain);
                self.store_name(name);
                Ok(())
            }
            Node::Array(_) | Node::Object(_) => self.spread_out(plain, is_new),
            _ => {
                self.reference(plain)?;
                match *self.tree.node(plain) {
                    Node::Member(..) => self.emit(Op::Swap),
                    Node::Item(..) | Node::Private(..) => self.emit(Op::Sink(2)),
                    _ => self.emit(Op::Sink(3)),
                }
                self.mark(plain);
                self.put(plain);
                self.emit(Op::Pop);
                Ok(())
            }
        }
    }

    fn give_from(&mut self, item: Id, source: Op, is_new: bool) -> Result<()> {
        let (target, other) = match *self.tree.node(item) {
            Node::Assign(target, other) => (target, Some(other)),
            _ => (item, None),
        };
        let plain = self.inside(target);
        let is_simple = matches!(
            self.tree.node(plain),
            Node::Name(_) | Node::Array(_) | Node::Object(_)
        );
        if is_simple {
            self.emit(source);
            return self.give(item, is_new);
        }
        self.reference(plain)?;
        self.emit(source);
        if let Some(other) = other {
            self.default_value(target, other)?;
        }
        self.mark(plain);
        self.put(plain);
        self.emit(Op::Pop);
        Ok(())
    }

    pub(super) fn default_value(&mut self, target: Id, other: Id) -> Result<()> {
        let name = match *self.tree.node(target) {
            Node::Name(name) => Some(name),
            _ => None,
        };
        let given = self.label();
        self.jump(Op::JumpIfDefined, given);
        self.named_value(other, name)?;
        self.here(given);
        Ok(())
    }

    fn spread_out(&mut self, target: Id, is_new: bool) -> Result<()> {
        self.mark(target);
        match self.tree.take(target) {
            Node::Array(items) => self.spread_array(&items, is_new),
            Node::Object(properties) => self.spread_object(&properties, is_new),
            _ => self.problem("Invalid destructuring target"),
        }
    }

    fn spread_array(&mut self, items: &[Id], is_new: bool) -> Result<()> {
        let iterator = self.slots(3);
        self.emit(Op::Iterate(iterator));
        let (start, height) = (count(self.ops.len()), self.height);
        self.layers.push(Layer::Walk {
            iterator,
            is_async: false,
        });
        for item in items {
            match *self.tree.node(*item) {
                Node::Gap => {
                    self.emit(Op::NextOrNothing(iterator));
                    self.emit(Op::Pop);
                }
                Node::Spread(target) => {
                    self.give_from(target, Op::RestOf(iterator), is_new)?;
                }
                _ => self.give_from(*item, Op::NextOrNothing(iterator), is_new)?,
            }
        }
        self.layers.pop();
        let end = count(self.ops.len());
        let after = self.label();
        self.emit(Op::Close(iterator));
        self.jump(Op::Jump, after);
        self.guard(start, end, height);
        self.emit(Op::CloseQuietly(iterator));
        self.emit(Op::Rethrow);
        self.height = height;
        self.here(after);
        Ok(())
    }

    pub(super) fn guard(&mut self, start: u32, end: u32, height: u32) {
        self.handlers.push(Handler {
            start,
            end,
            target: count(self.ops.len()),
            height,
            is_final: true,
        });
        self.height = height + 2;
    }

    fn spread_object(&mut self, properties: &[Property], is_new: bool) -> Result<()> {
        self.emit(Op::NeedObject);
        let has_rest = matches!(properties.last(), Some(Property::Spread(_)));
        let mut keys: Vec<u32> = Vec::new();
        for property in properties {
            let (name, target): (Option<Atom>, Id) = match *property {
                Property::Short { name, other, place } => {
                    self.emit(Op::Double);
                    self.get_named(name, has_rest, &mut keys);
                    if let Some(other) = other {
                        self.default_value(place, other)?;
                    }
                    self.give(place, is_new)?;
                    continue;
                }
                Property::Value { key, value } => match *self.tree.node(key) {
                    Node::Text(name) => (Some(name), value),
                    Node::Parens(inner) => {
                        self.emit(Op::Double);
                        self.value(inner)?;
                        self.emit(Op::ToKey);
                        if has_rest {
                            let slot = self.slots(1);
                            self.emit(Op::KeepLocal(slot));
                            keys.push(slot);
                        }
                        self.mark(key);
                        self.emit(Op::GetItem);
                        self.give(value, is_new)?;
                        continue;
                    }
                    _ => return self.problem("Invalid destructuring target"),
                },
                Property::Prototype(value) => (Some(crate::names::OWN_PROTO), value),
                Property::Spread(target) => {
                    for slot in &keys {
                        self.emit(Op::Local(*slot));
                    }
                    self.emit(Op::CopyRest(count(keys.len())));
                    self.give(target, is_new)?;
                    return Ok(());
                }
                Property::Method { .. } => {
                    return self.problem("Invalid destructuring target");
                }
            };
            self.emit(Op::Double);
            if let Some(name) = name {
                self.get_named(name, has_rest, &mut keys);
            }
            self.give(target, is_new)?;
        }
        self.emit(Op::Pop);
        Ok(())
    }

    fn get_named(&mut self, name: Atom, has_rest: bool, keys: &mut Vec<u32>) {
        if has_rest {
            let slot = self.slots(1);
            self.emit(Op::Text(name));
            self.emit(Op::SetLocal(slot));
            keys.push(slot);
        }
        let site = self.site(name);
        self.emit(Op::Get(site));
    }
}
