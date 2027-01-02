mod classes;
mod effects;
mod statements;
mod targets;
mod values;
mod withs;

use crate::atoms::Atom;
use crate::code::{Handler, Op, Source, Template, Traits};
use crate::draft::{Draft, Kind, Outside};
use crate::lexer::Problem;
use crate::names;
use crate::parser::FunctionTree;
use crate::tree::{Declared, DraftId, Id, Node, ScopeId, Spot, Tree};
use alloc::vec::Vec;

type Result<T> = core::result::Result<T, Problem>;

#[derive(Clone, Copy)]
struct Label(usize);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Exit {
    Break(Option<Atom>),
    Continue(Option<Atom>),
    Return,
}

enum Layer {
    Loop {
        names: Vec<Atom>,
        out: Label,
        again: Option<Label>,
    },
    Named {
        name: Atom,
        out: Label,
    },
    Final {
        kind: u32,
        value: u32,
        start: Label,
        exits: Vec<Exit>,
    },
    Walk {
        iterator: u32,
        is_async: bool,
    },
}

#[derive(Clone, Copy)]
enum Place {
    Local(u32),
    Cell(u32),
    Outside(u32),
    Own,
}

#[derive(Clone, Copy)]
struct Found {
    place: Place,
    needs_check: bool,
    declared: Option<Declared>,
}

struct Compiler<'a> {
    tree: &'a mut Tree,
    drafts: &'a mut Vec<Option<Draft>>,
    function: &'a FunctionTree<'a>,
    scope: ScopeId,
    ops: Vec<Op>,
    numbers: Vec<f64>,
    names: Vec<Atom>,
    handlers: Vec<Handler>,
    inner: Vec<Draft>,
    captures: Vec<(Atom, u32)>,
    templates: Vec<Template>,
    patterns: Vec<(Atom, Atom)>,
    places: Vec<(u32, u32)>,
    labels: Vec<(Option<u32>, Vec<u32>)>,
    layers: Vec<Layer>,
    pending_labels: Vec<Atom>,
    height: u32,
    locals: u32,
    free: Vec<u32>,
    place: u32,
    arguments: Option<u32>,
    result: Option<u32>,
    depth: u32,
    clears: Vec<(ScopeId, u32, usize)>,
    absent: Label,
    is_binding_parameters: bool,
}

const fn is_pseudo(name: Atom) -> bool {
    matches!(
        name,
        names::THIS | names::ARGUMENTS | names::NEW_TARGET | names::HOME | names::OWN_FUNCTION
    )
}

pub fn draft(
    tree: &mut Tree,
    drafts: &mut Vec<Option<Draft>>,
    function: &FunctionTree<'_>,
) -> Result<Draft> {
    let mut compiler = Compiler {
        tree,
        drafts,
        function,
        scope: function.scope,
        ops: Vec::new(),
        numbers: Vec::new(),
        names: Vec::new(),
        handlers: Vec::new(),
        inner: Vec::new(),
        captures: Vec::new(),
        templates: Vec::new(),
        patterns: Vec::new(),
        places: Vec::new(),
        labels: Vec::new(),
        layers: Vec::new(),
        pending_labels: Vec::new(),
        height: 0,
        locals: 0,
        free: Vec::new(),
        place: function.source.0,
        arguments: None,
        result: None,
        depth: 0,
        clears: Vec::new(),
        absent: Label(0),
        is_binding_parameters: false,
    };
    compiler.find_captured();
    compiler.whole()
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

impl Compiler<'_> {
    const fn is_top(&self) -> bool {
        matches!(self.function.kind, Kind::Script | Kind::Module)
    }

    fn find_captured(&mut self) {
        let first = self.function.scope.0 as usize;
        for scope in first..self.tree.scopes.len() {
            let drafts = self.tree.scopes[scope].drafts.clone();
            for id in drafts {
                let Some(draft) = &self.drafts[id.0 as usize] else {
                    continue;
                };
                let names: Vec<Atom> = draft.captures.iter().map(|(name, _)| *name).collect();
                for name in names {
                    self.capture_from(name, scope);
                }
            }
        }
    }

    fn capture_from(&mut self, name: Atom, mut scope: usize) {
        loop {
            let here = &mut self.tree.scopes[scope];
            if let Some(found) = here.find(name) {
                here.bindings[found].is_captured = true;
                return;
            }
            if scope == self.function.scope.0 as usize {
                let is_own = self.function.own_name == Some(name);
                let is_inside =
                    !here.is_arrow && is_pseudo(name) && (!self.is_top() || name == names::THIS);
                if is_own || is_inside {
                    let here = &mut self.tree.scopes[scope];
                    let declared = if is_own {
                        Declared::OwnName
                    } else {
                        Declared::Hidden
                    };
                    let place = here.add(name, declared);
                    here.bindings[place].is_captured = true;
                }
                return;
            }
            let Some(parent) = here.parent else { return };
            scope = parent.0 as usize;
        }
    }

    fn emit(&mut self, op: Op) {
        self.height = self.height.saturating_add_signed(effects::of(op));
        self.ops.push(op);
    }

    fn mark(&mut self, id: Id) {
        self.place = self.tree.place(id);
        self.note();
    }

    fn note(&mut self) {
        let at = count(self.ops.len());
        match self.places.last_mut() {
            Some((last, place)) if *last == at => *place = self.place,
            Some((_, place)) if *place == self.place => {}
            _ => self.places.push((at, self.place)),
        }
    }

    fn site(&mut self, name: Atom) -> u32 {
        self.names.push(name);
        count(self.names.len() - 1)
    }

    fn label(&mut self) -> Label {
        self.labels.push((None, Vec::new()));
        Label(self.labels.len() - 1)
    }

    fn here(&mut self, label: Label) {
        let at = count(self.ops.len());
        let (place, waiting) = &mut self.labels[label.0];
        *place = Some(at);
        for op in core::mem::take(waiting) {
            self.ops[op as usize] = with_target(self.ops[op as usize], at);
        }
    }

    fn jump(&mut self, op: fn(u32) -> Op, label: Label) {
        let at = count(self.ops.len());
        let target = self.labels[label.0].0;
        if target.is_none() {
            self.labels[label.0].1.push(at);
        }
        self.emit(op(target.unwrap_or(0)));
    }

    fn jump_back(&mut self, label: Label) {
        self.jump(Op::JumpBack, label);
    }

    fn slot(&mut self) -> u32 {
        self.free.pop().unwrap_or_else(|| {
            self.locals += 1;
            self.locals - 1
        })
    }

    const fn slots(&mut self, count: u32) -> u32 {
        self.locals += count;
        self.locals - count
    }

    fn release(&mut self, slot: u32) {
        self.free.push(slot);
    }

    fn deeper<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth > 1000 {
            return self.problem("The program is nested too deeply");
        }
        self.depth += 1;
        let result = work(self);
        self.depth -= 1;
        result
    }

    const fn problem<T>(&self, reason: &'static str) -> Result<T> {
        Err(Problem {
            reason,
            place: self.place,
        })
    }

    fn outside(&mut self, name: Atom) -> u32 {
        let found = self.captures.iter().position(|(known, _)| *known == name);
        count(found.unwrap_or_else(|| {
            self.captures.push((name, self.place));
            self.captures.len() - 1
        }))
    }

    fn find(&mut self, name: Atom) -> Found {
        self.find_from(name, self.scope)
    }

    fn find_from(&mut self, name: Atom, mut scope: ScopeId) -> Found {
        loop {
            let here = self.tree.scope(scope);
            let is_last = scope == self.function.scope;
            if let Some(found) = here.find(name) {
                let binding = here.bindings[found];
                let is_switch = here.is_switch;
                let declared = Some(binding.declared);
                let needs_check = (is_switch || !binding.is_ready)
                    && match binding.declared {
                        Declared::Let | Declared::Constant | Declared::Class => true,
                        Declared::Parameter => self.is_binding_parameters,
                        _ => false,
                    };
                let place = match binding.spot {
                    Spot::Local(slot) => Place::Local(slot),
                    Spot::Cell(slot) => Place::Cell(slot),
                    Spot::Unplaced => Place::Outside(self.outside(name)),
                };
                if needs_check {
                    self.tree.scope_mut(scope).bindings[found].is_checked = true;
                }
                return Found {
                    place,
                    needs_check,
                    declared,
                };
            }
            if is_last {
                let is_own = self.function.own_name == Some(name) && !self.is_top();
                return Found {
                    place: if is_own {
                        Place::Own
                    } else {
                        Place::Outside(self.outside(name))
                    },
                    needs_check: false,
                    declared: is_own.then_some(Declared::OwnName),
                };
            }
            let Some(parent) = here.parent else {
                return Found {
                    place: Place::Outside(self.outside(name)),
                    needs_check: false,
                    declared: None,
                };
            };
            scope = parent;
        }
    }

    fn load(&mut self, name: Atom) {
        if name == names::ARGUMENTS
            && let Some(slot) = self.arguments
        {
            self.emit(Op::Local(slot));
            return;
        }
        let found = self.find(name);
        self.emit(match (found.place, found.needs_check) {
            (Place::Local(slot), false) => Op::Local(slot),
            (Place::Local(slot), true) => Op::LocalChecked(slot),
            (Place::Cell(slot), false) => Op::Cell(slot),
            (Place::Cell(slot), true) => Op::CellChecked(slot),
            (Place::Outside(slot), _) => Op::Captured(slot),
            (Place::Own, _) => Op::OwnFunction,
        });
    }

    fn store(&mut self, name: Atom) {
        let found = self.find(name);
        match found.declared {
            Some(Declared::Constant | Declared::Import) => {
                if found.needs_check {
                    self.load(name);
                    self.emit(Op::Pop);
                }
                self.emit(Op::RefuseConstant(name));
                self.emit(Op::Pop);
                return;
            }
            Some(Declared::OwnName) => {
                if self.function.is_strict {
                    self.emit(Op::RefuseConstant(name));
                }
                self.emit(Op::Pop);
                return;
            }
            _ => {}
        }
        match found.place {
            Place::Local(slot) => {
                if found.needs_check {
                    self.emit(Op::CheckLocal(slot));
                }
                self.emit(Op::SetLocal(slot));
            }
            Place::Cell(slot) if found.needs_check => self.emit(Op::SetCellChecked(slot)),
            Place::Cell(slot) => self.emit(Op::SetCell(slot)),
            Place::Outside(slot) => self.emit(Op::SetCaptured(slot)),
            Place::Own => self.emit(Op::Pop),
        }
    }

    fn init(&mut self, name: Atom) {
        let found = self.find(name);
        self.emit(match found.place {
            Place::Local(slot) => Op::SetLocal(slot),
            Place::Cell(slot) => Op::SetCell(slot),
            Place::Outside(slot) => Op::InitCaptured(slot),
            Place::Own => Op::Pop,
        });
        let mut scope = self.scope;
        loop {
            let here = self.tree.scope_mut(scope);
            if let Some(found) = here.find(name) {
                here.bindings[found].is_ready = true;
                return;
            }
            match here.parent {
                Some(parent) if scope != self.function.scope => scope = parent,
                _ => return,
            }
        }
    }

    fn open_scope(&mut self, scope: ScopeId) -> Result<()> {
        self.scope = scope;
        for place in 0..self.tree.scope(scope).bindings.len() {
            let binding = self.tree.scope(scope).bindings[place];
            let slot = self.slots(1);
            let home = if binding.is_captured {
                self.emit(Op::NewCell(slot));
                Spot::Cell(slot)
            } else {
                if matches!(
                    binding.declared,
                    Declared::Let | Declared::Constant | Declared::Class
                ) {
                    self.clears.push((scope, slot, self.ops.len()));
                    self.emit(Op::ClearLocal(slot));
                }
                Spot::Local(slot)
            };
            self.tree.scope_mut(scope).bindings[place].spot = home;
        }
        self.functions(scope)
    }

    fn close_scope(&mut self, scope: ScopeId) {
        self.settle(scope);
        if let Some(parent) = self.tree.scope(scope).parent {
            self.scope = parent;
        }
    }

    fn settle(&mut self, scope: ScopeId) {
        let here = self.tree.scope(scope);
        while let Some((_, slot, at)) = self.clears.pop_if(|(owner, ..)| *owner == scope) {
            let is_needed = here.is_switch
                || here
                    .bindings
                    .iter()
                    .any(|binding| binding.is_checked && binding.spot == Spot::Local(slot));
            if !is_needed {
                self.ops[at] = Op::Nothing;
            }
        }
    }

    fn functions(&mut self, scope: ScopeId) -> Result<()> {
        for id in self.tree.scope(scope).functions.clone() {
            let Node::DeclareFunction { name, function, .. } = *self.tree.node(id) else {
                continue;
            };
            self.place = self.tree.place(id);
            self.closure(function, None)?;
            if self.function.kind == Kind::Script && scope == self.function.scope {
                self.emit(Op::DeclareFunction(name));
            } else {
                self.init(name);
            }
        }
        Ok(())
    }

    fn closure(&mut self, id: DraftId, name: Option<Atom>) -> Result<()> {
        let place = self.adopt(id, name)?;
        self.emit(Op::Closure(place));
        Ok(())
    }

    fn adopt(&mut self, id: DraftId, name: Option<Atom>) -> Result<u32> {
        let Some(mut draft) = self.drafts[id.0 as usize].take() else {
            return self.problem("A function is used twice");
        };
        if draft.name.is_none() {
            draft.name = name;
        }
        let captures = draft.captures.clone();
        for (name, _) in captures {
            let found = self.find(name);
            let source = match found.place {
                Place::Local(slot) | Place::Cell(slot) => Source::Local(slot),
                Place::Outside(place) => Source::Captured(place),
                Place::Own => return self.problem("A name is missing"),
            };
            let is_constant = matches!(found.declared, Some(Declared::Constant | Declared::Import))
                || found.declared == Some(Declared::OwnName) && self.function.is_strict;
            draft.outside.push(Outside::Found {
                source,
                is_constant,
            });
        }
        self.inner.push(draft);
        Ok(count(self.inner.len() - 1))
    }

    fn whole(mut self) -> Result<Draft> {
        let function = self.function;
        let scope = function.scope;
        self.locals = count(function.parameters.len());
        let uses_arguments = !self.is_top()
            && function.kind != Kind::Arrow
            && self.tree.scope(scope).find(names::ARGUMENTS).is_none()
            && self.tree.uses(names::ARGUMENTS, function.first);
        let captures_arguments = self.captured_pseudo(names::ARGUMENTS);
        let has_rest = function
            .parameters
            .iter()
            .any(|id| matches!(self.tree.node(*id), Node::Spread(_)));
        if self.is_top() {
            self.place_top(scope);
        }
        if function.kind == Kind::Script {
            self.declare_globals();
            self.result = Some(self.slots(1));
        } else if function.kind != Kind::Module {
            self.place_own(scope);
        }
        self.pseudo(scope);
        if uses_arguments && !captures_arguments {
            let slot = self.slots(1);
            self.emit(Op::Arguments);
            self.emit(Op::SetLocal(slot));
            self.arguments = Some(slot);
        }
        let is_lazy = function.is_generator;
        self.parameters()?;
        self.functions(scope)?;
        if is_lazy || function.kind == Kind::Module {
            self.emit(Op::Begin);
        }
        let mut length = 0;
        for id in function.parameters {
            if matches!(self.tree.node(*id), Node::Assign(..) | Node::Spread(_)) {
                break;
            }
            length += 1;
        }
        for statement in function.body {
            self.statement(*statement)?;
        }
        self.last_return();
        self.close_scope(scope);
        let declared = if function.kind == Kind::Module {
            let bindings = &self.tree.scope(scope).bindings;
            let list = bindings.iter().map(|binding| {
                let is_constant = matches!(binding.declared, Declared::Constant | Declared::Import);
                (binding.name, is_constant)
            });
            list.collect()
        } else {
            Vec::new()
        };
        let uses_this = self.ops.contains(&Op::This);
        self.squeeze();
        Ok(Draft {
            kind: function.kind,
            traits: Traits {
                is_async: function.is_async,
                is_generator: function.is_generator,
                is_strict: function.is_strict,
                uses_this,
                keeps_arguments: has_rest || uses_arguments || captures_arguments,
                is_class: matches!(function.kind, Kind::Constructor | Kind::ChildConstructor),
            },
            name: function.name,
            length,
            parameters: count(function.parameters.len()),
            locals: self.locals,
            ops: self.ops,
            numbers: self.numbers,
            names: self.names,
            handlers: self.handlers,
            inner: self.inner,
            captures: self.captures,
            outside: Vec::new(),
            templates: self.templates,
            patterns: self.patterns,
            places: self.places,
            range: function.source,
            declared,
        })
    }

    fn squeeze(&mut self) {
        let mut moved = Vec::with_capacity(self.ops.len() + 1);
        let mut kept = 0;
        for op in &self.ops {
            moved.push(kept);
            kept += u32::from(*op != Op::Nothing);
        }
        moved.push(kept);
        if kept as usize == self.ops.len() {
            return;
        }
        self.ops.retain(|op| *op != Op::Nothing);
        for op in &mut self.ops {
            if let Some(target) = target_of(*op) {
                *op = with_target(*op, moved[target as usize]);
            }
        }
        for handler in &mut self.handlers {
            handler.start = moved[handler.start as usize];
            handler.end = moved[handler.end as usize];
            handler.target = moved[handler.target as usize];
        }
        for (at, _) in &mut self.places {
            *at = moved[*at as usize];
        }
    }

    fn captured_pseudo(&self, name: Atom) -> bool {
        let here = self.tree.scope(self.function.scope);
        here.find(name)
            .is_some_and(|found| here.bindings[found].declared == Declared::Hidden)
    }

    fn pseudo(&mut self, scope: ScopeId) {
        for name in [
            names::THIS,
            names::ARGUMENTS,
            names::NEW_TARGET,
            names::HOME,
            names::OWN_FUNCTION,
        ] {
            if !self.captured_pseudo(name) {
                continue;
            }
            let op = match name {
                names::THIS if self.function.kind == Kind::ChildConstructor => continue,
                names::THIS => Op::This,
                names::ARGUMENTS => Op::Arguments,
                names::NEW_TARGET => Op::NewTarget,
                names::HOME => Op::Home,
                _ => Op::OwnFunction,
            };
            self.emit(op);
            self.init(name);
        }
        let own = self.function.own_name.filter(|name| {
            let here = self.tree.scope(scope);
            here.find(*name)
                .is_some_and(|found| here.bindings[found].declared == Declared::OwnName)
        });
        if let Some(name) = own {
            self.emit(Op::OwnFunction);
            self.init(name);
        }
    }

    fn declare_globals(&mut self) {
        for binding in &self.tree.scope(self.function.scope).bindings {
            self.ops.push(match binding.declared {
                Declared::Var => Op::DeclareVar(binding.name),
                Declared::Let | Declared::Class => Op::DeclareLet(binding.name),
                Declared::Constant => Op::DeclareConstant(binding.name),
                _ => continue,
            });
        }
    }

    fn place_top(&mut self, scope: ScopeId) {
        for place in 0..self.tree.scope(scope).bindings.len() {
            let binding = self.tree.scope(scope).bindings[place];
            let is_open = matches!(binding.declared, Declared::Var | Declared::Function);
            if binding.name == names::THIS {
                let slot = self.slots(1);
                self.emit(Op::NewCell(slot));
                self.tree.scope_mut(scope).bindings[place].spot = Spot::Cell(slot);
            } else if is_open && self.function.kind == Kind::Module {
                self.emit(Op::Undefined);
                let slot = self.outside(binding.name);
                self.emit(Op::InitCaptured(slot));
            }
        }
    }

    fn place_own(&mut self, scope: ScopeId) {
        if self.function.kind == Kind::ChildConstructor
            && self.tree.scope(scope).find(names::THIS).is_none()
        {
            let here = self.tree.scope_mut(scope);
            here.add(names::THIS, Declared::Hidden);
        }
        let parameters: Vec<Option<Atom>> = self
            .function
            .parameters
            .iter()
            .take(self.simple_parameters())
            .map(|id| match self.tree.node(*id) {
                Node::Name(name) => Some(*name),
                _ => None,
            })
            .collect();
        for place in 0..self.tree.scope(scope).bindings.len() {
            let binding = self.tree.scope(scope).bindings[place];
            let own = parameters
                .iter()
                .rposition(|name| *name == Some(binding.name));
            let slot = match own {
                Some(own) => count(own),
                None => self.slots(1),
            };
            let is_cleared = matches!(
                binding.declared,
                Declared::Let | Declared::Constant | Declared::Class
            ) || binding.name == names::THIS
                || binding.declared == Declared::Parameter && own.is_none();
            let home = if binding.is_captured {
                if own.is_some() {
                    self.emit(Op::Wrap(slot));
                } else {
                    self.emit(Op::NewCell(slot));
                    if !is_cleared {
                        self.emit(Op::Undefined);
                        self.emit(Op::SetCell(slot));
                    }
                }
                Spot::Cell(slot)
            } else {
                if is_cleared {
                    self.clears.push((scope, slot, self.ops.len()));
                    self.emit(Op::ClearLocal(slot));
                }
                Spot::Local(slot)
            };
            let binding = &mut self.tree.scope_mut(scope).bindings[place];
            binding.spot = home;
            binding.is_ready |= own.is_some();
            binding.is_checked |= binding.name == names::THIS;
        }
    }

    fn simple_parameters(&self) -> usize {
        let parameters = self.function.parameters;
        let is_name = |id: &Id| matches!(self.tree.node(*id), Node::Name(_));
        let first = parameters.iter().position(|id| !is_name(id));
        first.unwrap_or(parameters.len())
    }

    fn parameters(&mut self) -> Result<()> {
        let parameters = self.function.parameters;
        let simple = self.simple_parameters();
        self.is_binding_parameters = true;
        for (slot, id) in (0..).zip(parameters).skip(simple) {
            match *self.tree.node(*id) {
                Node::Spread(target) => {
                    self.emit(Op::RestArguments(slot));
                    self.bind(target)?;
                }
                Node::Assign(target, other) => {
                    self.emit(Op::Local(slot));
                    self.default_value(target, other)?;
                    self.bind(target)?;
                }
                _ => {
                    self.emit(Op::Local(slot));
                    self.bind(*id)?;
                }
            }
        }
        self.is_binding_parameters = false;
        Ok(())
    }

    fn last_return(&mut self) {
        match self.function.kind {
            Kind::ChildConstructor => {
                self.emit(Op::Undefined);
                self.load_this_raw();
                self.emit(Op::ReturnFromChild);
            }
            Kind::Script => {
                let result = self.result.unwrap_or(0);
                self.emit(Op::Local(result));
                self.emit(Op::Return);
            }
            _ => {
                self.emit(Op::Undefined);
                self.emit(Op::Return);
            }
        }
    }

    fn load_this_raw(&mut self) {
        let found = self.find(names::THIS);
        self.emit(match found.place {
            Place::Local(slot) => Op::Local(slot),
            Place::Cell(slot) => Op::Cell(slot),
            Place::Outside(slot) => Op::Captured(slot),
            Place::Own => Op::This,
        });
    }
}

const fn with_target(op: Op, target: u32) -> Op {
    match op {
        Op::Jump(_) => Op::Jump(target),
        Op::JumpBack(_) => Op::JumpBack(target),
        Op::JumpIf(_) => Op::JumpIf(target),
        Op::JumpUnless(_) => Op::JumpUnless(target),
        Op::JumpIfKeep(_) => Op::JumpIfKeep(target),
        Op::JumpUnlessKeep(_) => Op::JumpUnlessKeep(target),
        Op::JumpIfPresent(_) => Op::JumpIfPresent(target),
        Op::JumpIfAbsent(_) => Op::JumpIfAbsent(target),
        Op::JumpIfNoMethod(_) => Op::JumpIfNoMethod(target),
        Op::JumpIfDefined(_) => Op::JumpIfDefined(target),
        Op::JumpIfHole(_) => Op::JumpIfHole(target),
        other => other,
    }
}

const fn target_of(op: Op) -> Option<u32> {
    match op {
        Op::Jump(target)
        | Op::JumpBack(target)
        | Op::JumpIf(target)
        | Op::JumpUnless(target)
        | Op::JumpIfKeep(target)
        | Op::JumpUnlessKeep(target)
        | Op::JumpIfPresent(target)
        | Op::JumpIfAbsent(target)
        | Op::JumpIfNoMethod(target)
        | Op::JumpIfDefined(target)
        | Op::JumpIfHole(target) => Some(target),
        _ => None,
    }
}
