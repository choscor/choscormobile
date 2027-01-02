use super::{Compiler, Place, Result, count};
use crate::atoms::Atom;
use crate::code::{Kind, Op, Template};
use crate::lexer::Sign;
use crate::names;
use crate::tree::{self, Access, Id, Node, Property, Unary};

use alloc::vec::Vec;
use core::cell::Cell;

pub(super) const GETTER: u8 = 1;
pub(super) const SETTER: u8 = 2;
pub(super) const IS_LISTED: u8 = 4;

pub(super) const fn flags_of(access: Access) -> u8 {
    match access {
        Access::Plain => 0,
        Access::Getter => GETTER,
        Access::Setter => SETTER,
    }
}

const fn op_of(sign: Sign) -> Op {
    match sign {
        Sign::Plus => Op::Add,
        Sign::Minus => Op::Subtract,
        Sign::Times => Op::Multiply,
        Sign::Divide => Op::Divide,
        Sign::Rest => Op::Rest,
        Sign::Power => Op::Power,
        Sign::BitAnd => Op::BitAnd,
        Sign::BitOr => Op::BitOr,
        Sign::BitXor => Op::BitXor,
        Sign::ShiftLeft => Op::ShiftLeft,
        Sign::ShiftRight => Op::ShiftRight,
        Sign::ShiftRightPlain => Op::ShiftRightPlain,
        Sign::Less => Op::Less,
        Sign::LessOrEqual => Op::LessOrEqual,
        Sign::More => Op::More,
        Sign::MoreOrEqual => Op::MoreOrEqual,
        Sign::Same => Op::Same,
        Sign::NotSame => Op::NotSame,
        Sign::Equal => Op::Equal,
        _ => Op::NotEqual,
    }
}

impl Compiler<'_> {
    pub(super) fn value(&mut self, id: Id) -> Result<()> {
        self.deeper(|compiler| compiler.value_here(id))
    }

    fn value_here(&mut self, id: Id) -> Result<()> {
        match *self.tree.node(id) {
            Node::Null => self.emit(Op::Null),
            Node::Bool(true) => self.emit(Op::True),
            Node::Bool(false) => self.emit(Op::False),
            Node::Number(number) => self.number(number),
            Node::Big(digits) => self.emit(Op::Big(digits)),
            Node::Text(text) => self.emit(Op::Text(text)),
            Node::Pattern(body, flags) => {
                self.patterns.push((body, flags));
                self.emit(Op::Pattern(count(self.patterns.len() - 1)));
            }
            Node::Template(_) => return self.template(id),
            Node::Name(name) => {
                if name == names::UNDEFINED && self.is_plain_undefined() {
                    self.emit(Op::Undefined);
                    return Ok(());
                }
                self.mark(id);
                self.load_name(name, false);
            }
            Node::This => {
                self.mark(id);
                self.this();
            }
            Node::NewTarget => self.own(names::NEW_TARGET, Op::NewTarget),
            Node::ModuleAbout => self.emit(Op::ModuleAbout),
            Node::Array(_) => return self.array(id),
            Node::Object(_) => return self.object(id),
            Node::Function(draft) => return self.closure(draft, None),
            Node::Class(_) => return self.class(id, None),
            Node::Unary(unary, value) => return self.unary(unary, value),
            Node::Change {
                target,
                is_up,
                is_first,
            } => {
                self.mark(id);
                return self.change(target, is_up, is_first, true);
            }
            Node::Binary(..) => return self.binary(id),
            Node::InstanceOf(value, class) => {
                self.value(value)?;
                self.value(class)?;
                self.mark(id);
                self.emit(Op::InstanceOf);
            }
            Node::In(key, holder) => {
                self.value(key)?;
                self.value(holder)?;
                self.mark(id);
                self.emit(Op::In);
            }
            Node::PrivateIn(name, holder) => {
                self.value(holder)?;
                self.load(name);
                self.mark(id);
                self.emit(Op::HasPrivate);
            }
            Node::Either(sign, left, right) => {
                self.value(left)?;
                let end = self.label();
                self.jump(
                    match sign {
                        Sign::And => Op::JumpUnlessKeep,
                        Sign::Or => Op::JumpIfKeep,
                        _ => Op::JumpIfPresent,
                    },
                    end,
                );
                self.value(right)?;
                self.here(end);
            }
            Node::Choice(test, yes, no) => {
                let (other, end) = (self.label(), self.label());
                self.branch(test, false, other)?;
                self.value(yes)?;
                self.jump(Op::Jump, end);
                self.height -= 1;
                self.here(other);
                self.value(no)?;
                self.here(end);
            }
            Node::Parens(inner) => return self.value(inner),
            Node::Spread(_) | Node::Gap => return self.problem("Unexpected token"),
            _ => return self.other_value(id),
        }
        Ok(())
    }

    fn other_value(&mut self, id: Id) -> Result<()> {
        match *self.tree.node(id) {
            Node::Assign(target, value) => {
                self.mark(id);
                return self.assign(target, value, true);
            }
            Node::AssignBy(sign, target, value) => {
                self.mark(id);
                return self.assign_by(sign, target, value);
            }
            Node::Sequence(ref all) => {
                let all = all.clone();
                for (place, value) in all.iter().enumerate() {
                    if place + 1 == all.len() {
                        self.value(*value)?;
                    } else {
                        self.effect(*value)?;
                    }
                }
            }
            Node::Member(..)
            | Node::Item(..)
            | Node::Private(..)
            | Node::SuperMember(_)
            | Node::SuperItem(_) => return self.get(id, false),
            Node::Call(..) | Node::SuperCall(_) | Node::New(..) => return self.call(id),
            Node::Import(value) => {
                self.value(value)?;
                self.emit(Op::Import);
            }
            Node::Chain(inner) => return self.chain(id, inner, false),
            Node::Yield(value) => {
                match value {
                    Some(value) => self.value(value)?,
                    None => self.emit(Op::Undefined),
                }
                if self.function.is_async {
                    self.emit(Op::Await);
                }
                self.mark(id);
                self.emit(Op::Yield);
            }
            Node::YieldAll(value) => {
                let iterator = self.slots(3);
                self.value(value)?;
                self.mark(id);
                self.emit(if self.function.is_async {
                    Op::IterateAsync(iterator)
                } else {
                    Op::Iterate(iterator)
                });
                self.emit(Op::Undefined);
                self.emit(Op::Delegate(iterator));
            }
            Node::Await(value) => {
                self.value(value)?;
                self.mark(id);
                self.emit(Op::Await);
            }
            _ => return self.problem("Unexpected token"),
        }
        Ok(())
    }

    fn is_plain_undefined(&mut self) -> bool {
        let mut scope = Some(self.scope);
        while let Some(here) = scope {
            let here = self.tree.scope(here);
            if here.find(names::UNDEFINED).is_some() {
                return false;
            }
            scope = here.parent;
        }
        true
    }

    pub(super) fn number(&mut self, number: f64) {
        let whole = choscormobile_math::round(number.clamp(-2e9, 2e9));
        let is_minus_zero = number == 0.0 && number.is_sign_negative();
        if whole.to_bits() == number.to_bits() && !is_minus_zero {
            self.emit(Op::Int(crate::numbers::to_i32(number)));
            return;
        }
        let bits = number.to_bits();
        let known = self.numbers.iter().take(64);
        let place = known.clone().position(|known| known.to_bits() == bits);
        let place = place.unwrap_or_else(|| {
            self.numbers.push(number);
            self.numbers.len() - 1
        });
        self.emit(Op::Number(count(place)));
    }

    pub(super) fn this(&mut self) {
        match self.function.kind {
            Kind::Arrow => self.load(names::THIS),
            Kind::ChildConstructor => {
                let found = self.find(names::THIS);
                self.emit(match found.place {
                    Place::Local(slot) => Op::LocalChecked(slot),
                    Place::Cell(slot) => Op::CellChecked(slot),
                    _ => Op::This,
                });
            }
            _ => self.emit(Op::This),
        }
    }

    pub(super) fn own(&mut self, name: Atom, op: Op) {
        if self.function.kind == Kind::Arrow {
            self.load(name);
        } else {
            self.emit(op);
        }
    }

    pub(super) fn effect(&mut self, id: Id) -> Result<()> {
        match *self.tree.node(id) {
            Node::Change { target, is_up, .. } => {
                self.mark(id);
                self.change(target, is_up, true, false)
            }
            Node::Assign(target, value) => {
                self.mark(id);
                self.assign(target, value, false)
            }
            Node::Parens(inner) | Node::Unary(Unary::Void, inner) => self.effect(inner),
            Node::Sequence(ref all) => {
                for value in all.clone() {
                    self.effect(value)?;
                }
                Ok(())
            }
            Node::Either(sign @ (Sign::And | Sign::Or), left, right) => {
                let end = self.label();
                self.branch(left, sign == Sign::Or, end)?;
                self.effect(right)?;
                self.here(end);
                Ok(())
            }
            Node::Choice(test, yes, no) => {
                let (other, end) = (self.label(), self.label());
                self.branch(test, false, other)?;
                self.effect(yes)?;
                self.jump(Op::Jump, end);
                self.here(other);
                self.effect(no)?;
                self.here(end);
                Ok(())
            }
            _ => {
                self.value(id)?;
                self.emit(Op::Pop);
                Ok(())
            }
        }
    }

    pub(super) fn branch(&mut self, test: Id, jumps_if: bool, to: super::Label) -> Result<()> {
        match *self.tree.node(test) {
            Node::Parens(inner) => return self.branch(inner, jumps_if, to),
            Node::Unary(Unary::Not, inner) => return self.branch(inner, !jumps_if, to),
            Node::Either(sign @ (Sign::And | Sign::Or), left, right) => {
                if (sign == Sign::Or) == jumps_if {
                    self.deeper(|compiler| compiler.branch(left, jumps_if, to))?;
                } else {
                    let skip = self.label();
                    self.deeper(|compiler| compiler.branch(left, !jumps_if, skip))?;
                    self.branch(right, jumps_if, to)?;
                    self.here(skip);
                    return Ok(());
                }
                return self.branch(right, jumps_if, to);
            }
            _ => {}
        }
        self.value(test)?;
        self.jump(if jumps_if { Op::JumpIf } else { Op::JumpUnless }, to);
        Ok(())
    }

    fn unary(&mut self, unary: Unary, value: Id) -> Result<()> {
        if unary == Unary::Delete {
            return self.delete(value);
        }
        if unary == Unary::TypeOf
            && let inside = self.inside(value)
            && let Node::Name(name) = *self.tree.node(inside)
        {
            self.mark(inside);
            self.load_name(name, true);
            self.emit(Op::TypeOf);
            return Ok(());
        }
        self.value(value)?;
        self.mark(value);
        let op = match unary {
            Unary::Minus => Op::Minus,
            Unary::Plus => Op::ToNumber,
            Unary::Not => Op::Not,
            Unary::BitNot => Op::BitNot,
            Unary::TypeOf => Op::TypeOf,
            Unary::Void | Unary::Delete => {
                self.emit(Op::Pop);
                Op::Undefined
            }
        };
        self.emit(op);
        Ok(())
    }

    fn delete(&mut self, mut value: Id) -> Result<()> {
        while let Node::Parens(inner) = *self.tree.node(value) {
            value = inner;
        }
        match *self.tree.node(value) {
            Node::Member(holder, name) => {
                self.value(holder)?;
                self.emit(Op::Text(name));
                self.mark(value);
                self.emit(Op::Delete);
            }
            Node::Item(holder, key) => {
                self.value(holder)?;
                self.value(key)?;
                self.mark(value);
                self.emit(Op::Delete);
            }
            Node::Chain(inner) => return self.chain(value, inner, true),
            Node::Name(name) => {
                let holder = self.holder_of(name);
                let (held, end) = (self.label(), self.label());
                if let Some(holder) = holder {
                    self.emit(Op::Local(holder));
                    self.jump(Op::JumpIfPresent, held);
                }
                let found = self.find(name);
                match found.place {
                    Place::Outside(_) if found.declared.is_none() => {
                        self.emit(Op::DeleteGlobal(name));
                    }
                    _ => self.emit(Op::False),
                }
                if let Some(holder) = holder {
                    self.jump(Op::Jump, end);
                    self.here(held);
                    self.emit(Op::Text(name));
                    self.height -= 1;
                    self.emit(Op::Delete);
                    self.height += 1;
                    self.here(end);
                    self.release(holder);
                }
            }
            Node::SuperMember(_) | Node::SuperItem(_) => {
                self.this();
                self.emit(Op::Pop);
                self.emit(Op::Text(names::HOME));
                self.emit(Op::DeleteGlobal(names::HOME));
                self.emit(Op::Pop);
            }
            _ => {
                self.effect(value)?;
                self.emit(Op::True);
            }
        }
        Ok(())
    }

    fn binary(&mut self, id: Id) -> Result<()> {
        let mut chain = Vec::new();
        let mut left = id;
        while let Node::Binary(sign, first, second) = *self.tree.node(left) {
            chain.push((sign, second, left));
            left = first;
        }
        self.value(left)?;
        for (sign, right, place) in chain.into_iter().rev() {
            self.value(right)?;
            self.mark(place);
            self.emit(op_of(sign));
        }
        Ok(())
    }

    pub(super) fn apply(&mut self, sign: Sign) {
        self.emit(op_of(sign));
    }

    fn template(&mut self, id: Id) -> Result<()> {
        let Node::Template(template) = self.tree.take(id) else {
            return Ok(());
        };
        let tree::Template {
            tag,
            cooked,
            raw,
            parts,
        } = *template;
        if let Some(tag) = tag {
            self.callee(tag)?;
            self.templates.push(Template {
                cooked,
                raw,
                made: Cell::new(None),
            });
            self.emit(Op::Template(count(self.templates.len() - 1)));
            for part in &parts {
                self.value(*part)?;
            }
            self.mark(id);
            self.emit(Op::Call(count(parts.len() + 1)));
            return Ok(());
        }
        let mut pieces = 0;
        for (place, text) in cooked.iter().enumerate() {
            if let Some(text) = text
                && *text != names::EMPTY
            {
                self.emit(Op::Text(*text));
                pieces += 1;
            }
            if let Some(part) = parts.get(place) {
                self.value(*part)?;
                self.mark(*part);
                self.emit(Op::ToText);
                pieces += 1;
            }
        }
        match pieces {
            0 => self.emit(Op::Text(names::EMPTY)),
            1 => {}
            _ => self.emit(Op::Concat(pieces)),
        }
        Ok(())
    }

    fn array(&mut self, id: Id) -> Result<()> {
        let Node::Array(items) = self.tree.take(id) else {
            return Ok(());
        };
        let is_special = |id: &Id| matches!(self.tree.node(*id), Node::Spread(_) | Node::Gap);
        let plain = items.iter().position(is_special).unwrap_or(items.len());
        let first = plain.min(64);
        for item in &items[..first] {
            self.value(*item)?;
        }
        self.emit(Op::NewArray(count(first)));
        self.append(&items[first..])
    }

    fn append(&mut self, items: &[Id]) -> Result<()> {
        for item in items {
            match *self.tree.node(*item) {
                Node::Spread(all) => {
                    self.value(all)?;
                    self.mark(all);
                    self.emit(Op::AppendAll);
                }
                Node::Gap => self.emit(Op::AppendGap),
                _ => {
                    self.value(*item)?;
                    self.emit(Op::Append);
                }
            }
        }
        Ok(())
    }

    fn object(&mut self, id: Id) -> Result<()> {
        let Node::Object(properties) = self.tree.take(id) else {
            return Ok(());
        };
        self.emit(Op::NewObject);
        for property in properties {
            match property {
                Property::Value { key, value } => {
                    let name = self.key(key)?;
                    if let Some(name) = name {
                        self.named_value(value, Some(name))?;
                        let site = self.site(name);
                        self.emit(Op::Define(site));
                    } else {
                        self.value(value)?;
                        if self.is_nameless(value) {
                            self.emit(Op::NameBy(0));
                        }
                        self.emit(Op::DefineItem);
                    }
                }
                Property::Short { name, place, .. } => {
                    self.value(place)?;
                    let site = self.site(name);
                    self.emit(Op::Define(site));
                }
                Property::Method {
                    key,
                    function,
                    access,
                } => {
                    if let Some(name) = self.key(key)? {
                        self.emit(Op::Text(name));
                    }
                    self.closure(function, None)?;
                    let flags = flags_of(access);
                    self.emit(Op::NameBy(flags));
                    self.emit(Op::DefineMethod(flags | IS_LISTED));
                }
                Property::Prototype(value) => {
                    self.value(value)?;
                    self.emit(Op::SetPrototype);
                }
                Property::Spread(value) => {
                    self.value(value)?;
                    self.mark(value);
                    self.emit(Op::CopyAll);
                }
            }
        }
        Ok(())
    }

    pub(super) fn key(&mut self, key: Id) -> Result<Option<Atom>> {
        match *self.tree.node(key) {
            Node::Text(name) => Ok(Some(name)),
            Node::Parens(inner) => {
                self.value(inner)?;
                self.mark(key);
                self.emit(Op::ToKey);
                Ok(None)
            }
            _ => {
                self.value(key)?;
                Ok(None)
            }
        }
    }

    pub(super) fn is_nameless(&self, id: Id) -> bool {
        match self.tree.node(id) {
            Node::Function(draft) => self
                .inner
                .last()
                .filter(|_| self.drafts[draft.0 as usize].is_none())
                .is_some_and(|draft| draft.name.is_none()),
            Node::Class(class) => class.name.is_none(),
            Node::Parens(inner) => self.is_nameless(*inner),
            _ => false,
        }
    }

    pub(super) fn named_value(&mut self, id: Id, name: Option<Atom>) -> Result<()> {
        match *self.tree.node(id) {
            Node::Function(draft) => {
                self.mark(id);
                self.closure(draft, name)
            }
            Node::Class(_) => self.class(id, name),
            Node::Parens(inner) => self.named_value(inner, name),
            _ => self.value(id),
        }
    }

    pub(super) fn get(&mut self, id: Id, keeps_holder: bool) -> Result<()> {
        match *self.tree.node(id) {
            Node::Member(holder, name) => {
                self.holder(holder)?;
                self.mark(id);
                let site = self.site(name);
                self.emit(if keeps_holder {
                    Op::GetKeep(site)
                } else {
                    Op::Get(site)
                });
            }
            Node::Item(holder, key) => {
                self.holder(holder)?;
                self.value(key)?;
                self.mark(id);
                if keeps_holder {
                    self.emit(Op::GetItemKeep);
                    self.emit(Op::Swap);
                    self.emit(Op::Pop);
                } else {
                    self.emit(Op::GetItem);
                }
            }
            Node::Private(holder, name) => {
                self.holder(holder)?;
                self.load(name);
                self.mark(id);
                if keeps_holder {
                    self.emit(Op::GetPrivateKeep);
                    self.emit(Op::Swap);
                    self.emit(Op::Pop);
                } else {
                    self.emit(Op::GetPrivate);
                }
            }
            _ => {
                if keeps_holder {
                    self.this();
                }
                self.parent_key(id)?;
                self.mark(id);
                self.emit(Op::GetParent);
            }
        }
        Ok(())
    }

    pub(super) fn parent_key(&mut self, id: Id) -> Result<()> {
        self.this();
        self.own(names::HOME, Op::Home);
        match *self.tree.node(id) {
            Node::SuperItem(key) => {
                self.value(key)?;
                self.emit(Op::ToKey);
            }
            Node::SuperMember(name) => self.emit(Op::Text(name)),
            _ => {}
        }
        Ok(())
    }

    fn holder(&mut self, holder: Id) -> Result<()> {
        if let Node::Maybe(inner) = *self.tree.node(holder) {
            self.value(inner)?;
            let absent = self.absent;
            self.jump(Op::JumpIfAbsent, absent);
            return Ok(());
        }
        self.value(holder)
    }

    fn chain(&mut self, id: Id, inner: Id, is_deleted: bool) -> Result<()> {
        let (absent, end) = (self.label(), self.label());
        let old = core::mem::replace(&mut self.absent, absent);
        if is_deleted {
            self.delete(inner)?;
        } else {
            self.value(inner)?;
        }
        self.absent = old;
        self.jump(Op::Jump, end);
        self.height -= 1;
        self.here(absent);
        self.mark(id);
        self.emit(if is_deleted { Op::True } else { Op::Undefined });
        self.here(end);
        Ok(())
    }

    fn callee(&mut self, id: Id) -> Result<()> {
        match *self.tree.node(id) {
            Node::Member(..)
            | Node::Item(..)
            | Node::Private(..)
            | Node::SuperMember(_)
            | Node::SuperItem(_) => {
                self.get(id, true)?;
                self.emit(Op::Swap);
            }
            Node::Parens(inner)
                if matches!(
                    self.tree.node(inner),
                    Node::Member(..) | Node::Item(..) | Node::Private(..) | Node::Parens(_)
                ) =>
            {
                return self.callee(inner);
            }
            Node::Parens(inner) if matches!(self.tree.node(inner), Node::Chain(_)) => {
                let Node::Chain(link) = *self.tree.node(inner) else {
                    return Ok(());
                };
                if !matches!(
                    self.tree.node(link),
                    Node::Member(..) | Node::Item(..) | Node::Private(..)
                ) {
                    self.value(inner)?;
                    self.emit(Op::Undefined);
                    return Ok(());
                }
                let (absent, end) = (self.label(), self.label());
                let old = core::mem::replace(&mut self.absent, absent);
                self.callee(link)?;
                self.absent = old;
                self.jump(Op::Jump, end);
                self.height -= 2;
                self.here(absent);
                self.emit(Op::Undefined);
                self.emit(Op::Undefined);
                self.here(end);
            }
            Node::Name(name) if name != names::UNDEFINED => {
                self.mark(id);
                let holder = self.holder_of(name);
                self.load_from(holder, name, false);
                self.emit(holder.map_or(Op::Undefined, Op::Local));
            }
            Node::Maybe(inner) => {
                self.callee(inner)?;
                let absent = self.absent;
                self.jump(Op::JumpIfNoMethod, absent);
            }
            _ => {
                self.value(id)?;
                self.emit(Op::Undefined);
            }
        }
        Ok(())
    }

    fn call(&mut self, id: Id) -> Result<()> {
        match self.tree.take(id) {
            Node::Call(callee, values) => {
                self.callee(callee)?;
                let count = self.arguments_of(&values)?;
                self.mark(id);
                self.emit(count.map_or(Op::CallAll, Op::Call));
            }
            Node::New(class, values) => {
                self.value(class)?;
                let count = self.arguments_of(&values)?;
                self.mark(id);
                self.emit(count.map_or(Op::NewAll, Op::New));
            }
            Node::SuperCall(values) => {
                self.own(names::OWN_FUNCTION, Op::OwnFunction);
                self.own(names::NEW_TARGET, Op::NewTarget);
                self.emit(Op::NewArray(0));
                self.append(&values)?;
                self.mark(id);
                self.emit(Op::CallParent);
                self.init_this();
                self.own(names::OWN_FUNCTION, Op::OwnFunction);
                self.emit(Op::InitFields);
            }
            _ => {}
        }
        Ok(())
    }

    fn init_this(&mut self) {
        self.emit(Op::Double);
        let found = self.find(names::THIS);
        match found.place {
            Place::Local(slot) => {
                self.emit(Op::Local(slot));
                self.emit(Op::RefuseSecond);
                self.emit(Op::SetLocal(slot));
            }
            Place::Cell(slot) => {
                self.emit(Op::Cell(slot));
                self.emit(Op::RefuseSecond);
                self.emit(Op::SetCell(slot));
            }
            Place::Outside(slot) => {
                self.emit(Op::CapturedRaw(slot));
                self.emit(Op::RefuseSecond);
                self.emit(Op::InitCaptured(slot));
            }
            Place::Own => self.emit(Op::Pop),
        }
    }

    fn arguments_of(&mut self, values: &[Id]) -> Result<Option<u32>> {
        let has_spread = values
            .iter()
            .any(|id| matches!(self.tree.node(*id), Node::Spread(_)));
        if has_spread || values.len() > 200 {
            self.emit(Op::NewArray(0));
            self.append(values)?;
            return Ok(None);
        }
        for value in values {
            self.value(*value)?;
        }
        Ok(Some(count(values.len())))
    }
}
