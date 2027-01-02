use super::{Compiler, Exit, Layer, Result, count};
use crate::atoms::Atom;
use crate::code::{Kind, Op};
use crate::names;
use crate::tree::{Access, Declared, Each, Id, Loop, Node, ScopeId, Spot, Switch, Try, Walk};
use alloc::vec::Vec;

const THROWN: i32 = 1;
const FIRST_EXIT: i32 = 2;

impl Compiler<'_> {
    pub(super) fn statement(&mut self, id: Id) -> Result<()> {
        self.deeper(|compiler| compiler.statement_here(id))
    }

    fn statement_here(&mut self, id: Id) -> Result<()> {
        let names = core::mem::take(&mut self.pending_labels);
        if let Some(result) = self.result
            && matches!(
                self.tree.node(id),
                Node::If(..)
                    | Node::While(..)
                    | Node::DoWhile(..)
                    | Node::For(_)
                    | Node::ForEach(_)
                    | Node::Try(_)
                    | Node::Switch(_)
                    | Node::With(..)
            )
        {
            self.emit(Op::Undefined);
            self.emit(Op::SetLocal(result));
        }
        match *self.tree.node(id) {
            Node::Expression(value) => return self.expression(value),
            Node::Declare(declared, _) => return self.declaration(id, declared),
            Node::DeclareFunction {
                name,
                also_outside: true,
                ..
            } => self.share_function(name),
            Node::DeclareClass(name, class) => {
                self.class(class, None)?;
                self.init(name);
            }
            Node::Default(value) => {
                self.named_value(value, Some(names::DEFAULT))?;
                self.init(names::MODULE_DEFAULT);
            }
            Node::Field(key, value) => return self.field(key, value),
            Node::PrivateMethod {
                name,
                holder,
                access,
            } => {
                self.emit(Op::This);
                self.load(name);
                self.load(holder);
                self.emit(Op::PrivateMethod(match access {
                    Access::Plain => 0,
                    Access::Getter => super::values::GETTER,
                    Access::Setter => super::values::SETTER,
                }));
                self.emit(Op::Pop);
            }
            Node::If(test, yes, no) => {
                let other = self.label();
                self.branch(test, false, other)?;
                self.statement(yes)?;
                if let Some(no) = no {
                    let end = self.label();
                    self.jump(Op::Jump, end);
                    self.here(other);
                    self.statement(no)?;
                    self.here(end);
                } else {
                    self.here(other);
                }
            }
            Node::While(test, body) => {
                let (again, out) = self.enter_loop(names);
                self.here(again);
                self.branch(test, false, out)?;
                self.statement(body)?;
                self.jump_back(again);
                self.leave_loop();
            }
            Node::DoWhile(body, test) => {
                let start = self.label();
                let (again, out) = self.enter_loop(names);
                self.here(start);
                self.statement(body)?;
                self.here(again);
                self.branch(test, false, out)?;
                self.jump_back(start);
                self.leave_loop();
            }
            Node::Return(value) => return self.returned(value),
            Node::Break(name) => self.exit(Exit::Break(name)),
            Node::Continue(name) => self.exit(Exit::Continue(name)),
            Node::Throw(value) => {
                self.value(value)?;
                self.mark(id);
                self.emit(Op::Throw);
            }
            Node::Label(name, body) => return self.labelled(names, name, body),
            _ => return self.big_statement(id, names),
        }
        Ok(())
    }

    fn big_statement(&mut self, id: Id, names: Vec<Atom>) -> Result<()> {
        match self.tree.take(id) {
            Node::Block(scope, body) => self.block(scope, &body),
            Node::With(value, scope, body) => {
                self.value(value)?;
                self.mark(value);
                self.emit(Op::WithObject);
                self.open_scope(scope)?;
                if let Some(name) = self.tree.scope(scope).with {
                    self.init(name);
                }
                self.statement(body)?;
                self.close_scope(scope);
                Ok(())
            }
            Node::For(here) => self.for_loop(&here, names),
            Node::ForEach(walk) => self.for_each(&walk, names),
            Node::Try(attempt) => self.attempt(&attempt),
            Node::Switch(switch) => self.switch(&switch),
            _ => Ok(()),
        }
    }

    fn expression(&mut self, value: Id) -> Result<()> {
        if let Some(result) = self.result {
            self.value(value)?;
            self.emit(Op::SetLocal(result));
            return Ok(());
        }
        self.effect(value)
    }

    fn declaration(&mut self, id: Id, declared: Declared) -> Result<()> {
        let Node::Declare(_, all) = self.tree.take(id) else {
            return Ok(());
        };
        for (target, value) in all {
            let name = match *self.tree.node(target) {
                Node::Name(name) => Some(name),
                _ => None,
            };
            match value {
                Some(value) => self.named_value(value, name)?,
                None if declared == Declared::Var => continue,
                None => self.emit(Op::Undefined),
            }
            self.mark(target);
            if declared == Declared::Var {
                self.set_var(target)?;
            } else {
                self.bind(target)?;
            }
        }
        Ok(())
    }

    fn set_var(&mut self, target: Id) -> Result<()> {
        match *self.tree.node(target) {
            Node::Name(name) => {
                self.store_name(name);
                Ok(())
            }
            _ => self.give_to(target),
        }
    }

    fn share_function(&mut self, name: Atom) {
        self.load(name);
        let scope = self.scope;
        self.scope = self.function.scope;
        self.store(name);
        self.scope = scope;
    }

    fn field(&mut self, key: Id, value: Option<Id>) -> Result<()> {
        if let Node::Function(draft) = *self.tree.node(key) {
            self.own(names::HOME, Op::Home);
            self.emit(Op::Undefined);
            self.closure(draft, None)?;
            self.emit(Op::SetHomeOf);
            self.emit(Op::Swap);
            self.emit(Op::Pop);
            self.emit(Op::This);
            self.emit(Op::Call(0));
            self.emit(Op::Pop);
            return Ok(());
        }
        self.emit(Op::This);
        let name = match *self.tree.node(key) {
            Node::Text(name) => Some(name),
            Node::Private(_, name) => {
                self.load(name);
                None
            }
            Node::Name(holder) => {
                self.load(holder);
                None
            }
            _ => None,
        };
        let is_private = matches!(self.tree.node(key), Node::Private(..));
        match value {
            Some(value) => {
                let given = match *self.tree.node(key) {
                    Node::Private(_, name) => Some(name),
                    _ => name,
                };
                self.named_value(value, given)?;
                if given.is_none() && self.is_nameless(value) {
                    self.emit(Op::NameBy(0));
                }
            }
            None => self.emit(Op::Undefined),
        }
        self.mark(key);
        if let Some(name) = name {
            let site = self.site(name);
            self.emit(Op::Define(site));
        } else if is_private {
            self.emit(Op::DefinePrivate);
        } else {
            self.emit(Op::DefineItem);
        }
        self.emit(Op::Pop);
        Ok(())
    }

    fn enter_loop(&mut self, names: Vec<Atom>) -> (super::Label, super::Label) {
        let (again, out) = (self.label(), self.label());
        self.layers.push(Layer::Loop {
            names,
            out,
            again: Some(again),
        });
        (again, out)
    }

    fn leave_loop(&mut self) {
        if let Some(Layer::Loop { out, .. } | Layer::Named { out, .. }) = self.layers.pop() {
            self.here(out);
        }
    }

    fn labelled(&mut self, mut names: Vec<Atom>, name: Atom, body: Id) -> Result<()> {
        names.push(name);
        let is_loop = matches!(
            self.tree.node(body),
            Node::For(_) | Node::ForEach(_) | Node::While(..) | Node::DoWhile(..) | Node::Label(..)
        );
        if is_loop {
            self.pending_labels = names;
            return self.statement(body);
        }
        for name in &names {
            let out = self.label();
            self.layers.push(Layer::Named { name: *name, out });
        }
        self.statement(body)?;
        for _ in &names {
            self.leave_loop();
        }
        Ok(())
    }

    fn returned(&mut self, value: Option<Id>) -> Result<()> {
        match value {
            Some(value) => self.value(value)?,
            None => self.emit(Op::Undefined),
        }
        if value.is_some() && self.function.is_async && self.function.is_generator {
            self.emit(Op::Await);
        }
        self.exit(Exit::Return);
        Ok(())
    }

    fn exit(&mut self, exit: Exit) {
        let height = self.height;
        self.exit_from(exit, self.layers.len());
        self.height = height.saturating_sub(u32::from(exit == Exit::Return));
    }

    fn exit_from(&mut self, exit: Exit, mut depth: usize) {
        while depth > 0 {
            depth -= 1;
            match &mut self.layers[depth] {
                Layer::Loop { names, out, again } => {
                    let (out, again) = (*out, *again);
                    match exit {
                        Exit::Break(None) => return self.jump(Op::Jump, out),
                        Exit::Break(Some(name)) if names.contains(&name) => {
                            return self.jump(Op::Jump, out);
                        }
                        Exit::Continue(None) => {
                            if let Some(again) = again {
                                return self.jump(Op::Jump, again);
                            }
                        }
                        Exit::Continue(Some(name)) if names.contains(&name) => {
                            if let Some(again) = again {
                                return self.jump(Op::Jump, again);
                            }
                        }
                        _ => {}
                    }
                }
                Layer::Named { name, out } => {
                    if exit == Exit::Break(Some(*name)) {
                        let out = *out;
                        return self.jump(Op::Jump, out);
                    }
                }
                Layer::Final {
                    kind,
                    value,
                    start,
                    exits,
                } => {
                    let (kind, value, start) = (*kind, *value, *start);
                    let known = exits.iter().position(|known| *known == exit);
                    let place = known.unwrap_or_else(|| {
                        exits.push(exit);
                        exits.len() - 1
                    });
                    if exit == Exit::Return {
                        self.emit(Op::SetLocal(value));
                    }
                    let number = FIRST_EXIT + i32::try_from(place).unwrap_or(0);
                    self.emit(Op::Int(number));
                    self.emit(Op::SetLocal(kind));
                    return self.jump(Op::Jump, start);
                }
                Layer::Walk { iterator, is_async } => {
                    let (iterator, is_async) = (*iterator, *is_async);
                    let stays = matches!(exit, Exit::Continue(_)) && self.stays_at(exit, depth);
                    if !stays {
                        self.close(iterator, is_async);
                    }
                }
            }
        }
        if exit == Exit::Return {
            if self.function.kind == Kind::ChildConstructor {
                self.load_this_raw();
                self.emit(Op::ReturnFromChild);
            } else {
                self.emit(Op::Return);
            }
        }
    }

    fn stays_at(&self, exit: Exit, depth: usize) -> bool {
        match (depth.checked_sub(1).map(|below| &self.layers[below]), exit) {
            (Some(Layer::Loop { .. }), Exit::Continue(None)) => true,
            (Some(Layer::Loop { names, .. }), Exit::Continue(Some(name))) => names.contains(&name),
            _ => false,
        }
    }

    fn close(&mut self, iterator: u32, is_async: bool) {
        if is_async {
            self.emit(Op::CloseAsync(iterator));
            self.emit(Op::Await);
            self.emit(Op::CheckClosed);
        } else {
            self.emit(Op::Close(iterator));
        }
    }

    fn block(&mut self, scope: ScopeId, body: &[Id]) -> Result<()> {
        self.open_scope(scope)?;
        for statement in body {
            self.statement(*statement)?;
        }
        self.close_scope(scope);
        Ok(())
    }

    fn renew(&mut self, scope: ScopeId) {
        for place in 0..self.tree.scope(scope).bindings.len() {
            if let Spot::Cell(slot) = self.tree.scope(scope).bindings[place].spot {
                self.emit(Op::Renew(slot));
            }
        }
    }

    fn for_loop(&mut self, here: &Loop, names: Vec<Atom>) -> Result<()> {
        self.open_scope(here.scope)?;
        if let Some(start) = here.start {
            if let Node::Expression(start) = *self.tree.node(start) {
                self.effect(start)?;
            } else {
                self.statement(start)?;
            }
        }
        self.renew(here.scope);
        let top = self.label();
        let (again, out) = self.enter_loop(names);
        self.here(top);
        if let Some(test) = here.test {
            self.branch(test, false, out)?;
        }
        self.statement(here.body)?;
        self.here(again);
        self.renew(here.scope);
        if let Some(next) = here.next {
            self.effect(next)?;
        }
        self.jump_back(top);
        self.leave_loop();
        self.close_scope(here.scope);
        Ok(())
    }

    fn for_each(&mut self, walk: &Walk, names: Vec<Atom>) -> Result<()> {
        let iterator = self.slots(3);
        let is_lexical = matches!(walk.declared, Some(Declared::Let | Declared::Constant));
        if is_lexical {
            self.open_scope(walk.scope)?;
            self.value(walk.source)?;
            self.settle(walk.scope);
            self.scope = self.tree.scope(walk.scope).parent.unwrap_or(self.scope);
        } else {
            self.value(walk.source)?;
        }
        self.mark(walk.source);
        self.emit(match walk.each {
            Each::Keys => Op::Keys(iterator),
            Each::Values => Op::Iterate(iterator),
            Each::AsyncValues => Op::IterateAsync(iterator),
        });
        let is_async = walk.each == Each::AsyncValues;
        let (again, _) = self.enter_loop(names);
        let done = self.label();
        self.here(again);
        match walk.each {
            Each::Keys => self.emit(Op::NextKey(iterator)),
            Each::Values => self.emit(Op::Next(iterator)),
            Each::AsyncValues => {
                self.emit(Op::NextAsync(iterator));
                self.emit(Op::Await);
                self.emit(Op::Unpack(iterator));
            }
        }
        self.jump(Op::JumpIfHole, done);
        let (start, height) = (count(self.ops.len()), self.height - 1);
        if walk.each != Each::Keys {
            self.layers.push(Layer::Walk { iterator, is_async });
        }
        self.open_scope(walk.scope)?;
        if is_lexical {
            self.bind(walk.target)?;
        } else if walk.declared.is_some() {
            self.set_var(walk.target)?;
        } else {
            self.give_to(walk.target)?;
        }
        self.statement(walk.body)?;
        self.close_scope(walk.scope);
        let end = count(self.ops.len());
        self.jump_back(again);
        if walk.each != Each::Keys {
            self.layers.pop();
            self.guard(start, end, height);
            if is_async {
                let kind = self.slots(2);
                self.emit(Op::SetLocal(kind));
                self.emit(Op::SetLocal(kind + 1));
                let quiet = count(self.ops.len());
                self.emit(Op::CloseAsync(iterator));
                self.emit(Op::Await);
                self.emit(Op::Pop);
                let after = count(self.ops.len());
                let next = self.label();
                self.jump(Op::Jump, next);
                self.guard(quiet, after, height);
                self.emit(Op::Pop);
                self.emit(Op::Pop);
                self.here(next);
                self.emit(Op::Local(kind + 1));
                self.emit(Op::Local(kind));
            } else {
                self.emit(Op::CloseQuietly(iterator));
            }
            self.emit(Op::Rethrow);
            self.height = height;
        }
        self.here(done);
        self.height = height + 1;
        self.emit(Op::Pop);
        self.leave_loop();
        Ok(())
    }

    fn attempt(&mut self, attempt: &Try) -> Result<()> {
        let Some(at_end) = attempt.at_end else {
            return self.catching(attempt);
        };
        let (kind, value) = (self.slots(1), self.slots(1));
        let start = self.label();
        self.layers.push(Layer::Final {
            kind,
            value,
            start,
            exits: Vec::new(),
        });
        let (from, height) = (count(self.ops.len()), self.height);
        if attempt.handler.is_some() {
            self.catching(attempt)?;
        } else {
            self.statement(attempt.body)?;
        }
        let to = count(self.ops.len());
        let Some(Layer::Final { exits, .. }) = self.layers.pop() else {
            return Ok(());
        };
        self.emit(Op::Int(0));
        self.emit(Op::SetLocal(kind));
        self.jump(Op::Jump, start);
        self.guard(from, to, height);
        let way = self.slots(1);
        self.emit(Op::SetLocal(way));
        self.emit(Op::SetLocal(value));
        self.emit(Op::Int(THROWN));
        self.emit(Op::SetLocal(kind));
        self.here(start);
        self.height = height;
        let result = self.result.take();
        self.statement(at_end)?;
        self.result = result;
        let calm = self.label();
        self.if_kind(kind, THROWN, calm);
        self.emit(Op::Local(value));
        self.emit(Op::Local(way));
        self.emit(Op::Rethrow);
        self.height = height;
        self.here(calm);
        for (number, exit) in (FIRST_EXIT..).zip(exits) {
            let next = self.label();
            self.if_kind(kind, number, next);
            if exit == Exit::Return {
                self.emit(Op::Local(value));
            }
            self.exit(exit);
            self.height = height;
            self.here(next);
        }
        Ok(())
    }

    fn if_kind(&mut self, kind: u32, number: i32, other: super::Label) {
        self.emit(Op::Local(kind));
        self.emit(Op::Int(number));
        self.emit(Op::Same);
        self.jump(Op::JumpUnless, other);
    }

    fn catching(&mut self, attempt: &Try) -> Result<()> {
        let (from, height) = (count(self.ops.len()), self.height);
        self.statement(attempt.body)?;
        let to = count(self.ops.len());
        let end = self.label();
        self.jump(Op::Jump, end);
        self.guard(from, to, height);
        if let Some(handler) = self.handlers.last_mut() {
            handler.is_final = false;
        }
        self.emit(Op::Pop);
        self.open_scope(attempt.scope)?;
        match attempt.caught {
            Some(caught) => self.bind(caught)?,
            None => self.emit(Op::Pop),
        }
        if let Some(handler) = attempt.handler {
            self.statement(handler)?;
        }
        self.close_scope(attempt.scope);
        self.here(end);
        Ok(())
    }

    fn switch(&mut self, switch: &Switch) -> Result<()> {
        self.value(switch.value)?;
        let value = self.slots(1);
        self.emit(Op::SetLocal(value));
        let out = self.label();
        self.layers.push(Layer::Loop {
            names: Vec::new(),
            out,
            again: None,
        });
        self.open_scope(switch.scope)?;
        let labels: Vec<_> = switch.cases.iter().map(|_| self.label()).collect();
        for ((test, _), label) in switch.cases.iter().zip(&labels) {
            if let Some(test) = test {
                self.emit(Op::Local(value));
                self.value(*test)?;
                self.emit(Op::Same);
                self.jump(Op::JumpIf, *label);
            }
        }
        let other = switch.cases.iter().position(|(test, _)| test.is_none());
        self.jump(Op::Jump, other.map_or(out, |other| labels[other]));
        for ((_, body), label) in switch.cases.iter().zip(&labels) {
            self.here(*label);
            for statement in body {
                self.statement(*statement)?;
            }
        }
        self.close_scope(switch.scope);
        self.leave_loop();
        Ok(())
    }

    pub(super) fn give_to(&mut self, target: Id) -> Result<()> {
        self.give(target, false)
    }
}
