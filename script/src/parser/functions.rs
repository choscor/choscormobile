use super::{Context, FunctionTree, Parser, Result};
use crate::atoms::Atom;
use crate::compile;
use crate::draft::Kind as FunctionKind;
use crate::lexer::{Kind, Sign, Word};
use crate::names;
use crate::tree::{Access, Declared, DraftId, Id, Node, Property, ScopeId};
use alloc::vec::Vec;
use core::mem::replace;

pub(super) const OCTAL: &str = "Octal literals are not allowed in strict mode";

struct Mark {
    size: (usize, usize),
    drafts: usize,
    place: u32,
}

pub(super) struct Heading {
    pub kind: FunctionKind,
    pub is_async: bool,
    pub is_generator: bool,
    pub name: Option<Atom>,
    pub own_name: Option<Atom>,
    pub access: Access,
    pub start: u32,
}

impl Parser<'_> {
    fn mark(&self) -> Mark {
        Mark {
            size: self.tree.size(),
            drafts: self.tree.scope(self.scope).drafts.len(),
            place: self.token.start,
        }
    }

    pub(super) fn enter(&mut self, heading: &Heading, scope: ScopeId, size: (usize, usize)) {
        let is_arrow = heading.kind == FunctionKind::Arrow;
        let here = self.tree.scope_mut(scope);
        here.is_function = true;
        here.is_arrow = is_arrow;
        let is_strict = self.context.is_strict;
        let context = Context {
            kind: heading.kind,
            is_async: heading.is_async,
            is_generator: heading.is_generator,
            is_strict,
            is_in_parameters: false,
            is_simple: true,
            refuses_await: false,
            double: None,
            seen: self.seen,
            scope,
            labels: Vec::new(),
            loops: 0,
            breaks: 0,
            start: heading.start,
            size,
        };
        self.outer.push(replace(&mut self.context, context));
        self.scope = scope;
    }

    pub(super) fn leave(
        &mut self,
        heading: &Heading,
        parameters: &[Id],
        body: &[Id],
        end: u32,
    ) -> Result<DraftId> {
        let function = FunctionTree {
            kind: heading.kind,
            is_async: heading.is_async,
            is_generator: heading.is_generator,
            is_strict: self.context.is_strict,
            scope: self.context.scope,
            name: heading.name,
            own_name: heading.own_name,
            parameters,
            body,
            source: (heading.start, end),
            first: self.context.size.0,
        };
        let draft = compile::draft(&mut self.tree, &mut self.drafts, &function)?;
        let scope = self.tree.scope(self.context.scope).parent;
        self.scope = scope.unwrap_or(self.scope);
        self.tree.shrink(self.context.size);
        self.seen = self.context.seen;
        if let Some(outer) = self.outer.pop() {
            self.context = outer;
        }
        Ok(self.keep(draft))
    }

    pub(super) fn plain_arrow(&mut self) -> Result<Option<Id>> {
        let Kind::Name(name) = self.token.kind else {
            return Ok(None);
        };
        let next = self.peek()?;
        let is_async = name == names::ASYNC
            && !self.token.has_escape
            && !next.is_on_new_line
            && matches!(next.kind, Kind::Name(_));
        if is_async {
            let old = (self.lexer, self.token, self.last_end);
            let mark = self.mark();
            self.advance()?;
            if self.peek()?.kind == Kind::Sign(Sign::Arrow) {
                let place = self.token.start;
                let Kind::Name(name) = self.advance()?.kind else {
                    return self.unexpected();
                };
                if name == names::AWAIT {
                    return self.problem_at("Unexpected reserved word", place);
                }
                let parameter = self.node(Node::Name(name), place);
                return self.arrow(&mark, &[parameter], true).map(Some);
            }
            (self.lexer, self.token, self.last_end) = old;
            return Ok(None);
        }
        if next.kind != Kind::Sign(Sign::Arrow) {
            return Ok(None);
        }
        let mark = self.mark();
        let place = self.token.start;
        let name = self.binding_name()?;
        let parameter = self.node(Node::Name(name), place);
        self.arrow(&mark, &[parameter], false).map(Some)
    }

    pub(super) fn parens(&mut self) -> Result<Id> {
        let mark = self.mark();
        self.advance()?;
        let old = self.cover.take();
        let (items, only_arrow) = self.covered()?;
        if self.is(Sign::Arrow) && !self.token.is_on_new_line {
            self.cover = old;
            return self.arrow(&mark, &items, false);
        }
        if only_arrow || items.is_empty() {
            return self.unexpected();
        }
        if let Some(place) = self.cover {
            return self.problem_at("Invalid shorthand property initializer", place);
        }
        self.cover = old;
        let inner = if let [only] = items[..] {
            only
        } else {
            self.node(Node::Sequence(items.into()), mark.place)
        };
        Ok(self.node(Node::Parens(inner), mark.place))
    }

    fn covered(&mut self) -> Result<(Vec<Id>, bool)> {
        let old = replace(&mut self.allows_in, true);
        let mut items = Vec::new();
        let mut only_arrow = false;
        while !self.is(Sign::CloseParen) {
            let place = self.token.start;
            if self.eat(Sign::Spread)? {
                let value = self.assignment()?;
                items.push(self.node(Node::Spread(value), place));
                only_arrow = true;
                if !self.is(Sign::CloseParen) {
                    return self.unexpected();
                }
                break;
            }
            items.push(self.assignment()?);
            if !self.is(Sign::CloseParen) {
                self.expect(Sign::Comma)?;
                only_arrow = self.is(Sign::CloseParen);
            }
        }
        self.advance()?;
        self.allows_in = old;
        Ok((items, only_arrow))
    }

    fn arrow(&mut self, mark: &Mark, parameters: &[Id], is_async: bool) -> Result<Id> {
        if self.token.is_on_new_line {
            return self.unexpected();
        }
        let is_before = |place: Option<u32>| place.is_none_or(|place| place < mark.place);
        if !is_before(self.seen.pause) || is_async && !is_before(self.seen.awaited_name) {
            return self.problem("Unexpected await or yield in parameters");
        }
        let outer = self.scope;
        let scope = self.tree.open(Some(outer));
        let drafts = self.tree.scope_mut(outer).drafts.split_off(mark.drafts);
        self.tree.scope_mut(scope).drafts = drafts;
        for inner in &mut self.tree.scopes[mark.size.1..scope.0 as usize] {
            if inner.parent == Some(outer) {
                inner.parent = Some(scope);
            }
        }
        let heading = Heading {
            kind: FunctionKind::Arrow,
            is_async,
            is_generator: false,
            name: None,
            own_name: None,
            access: Access::Plain,
            start: mark.place,
        };
        self.expect(Sign::Arrow)?;
        self.enter(&heading, scope, mark.size);
        for parameter in parameters {
            self.parameter(*parameter)?;
        }
        self.context.is_simple = self.are_simple(parameters);
        let (body, end) = if self.is(Sign::OpenBrace) {
            self.braces()?
        } else {
            let allows_in = self.allows_in;
            let place = self.token.start;
            let value = self.value()?;
            self.allows_in = allows_in;
            let body = self.node(Node::Return(Some(value)), place);
            (Vec::from([body]), self.last_end)
        };
        self.check_names(&heading, parameters)?;
        let draft = self.leave(&heading, parameters, &body, end)?;
        Ok(self.node(Node::Function(draft), mark.place))
    }

    fn are_simple(&self, parameters: &[Id]) -> bool {
        let is_name = |id: &Id| matches!(self.tree.node(*id), Node::Name(_));
        parameters.iter().all(is_name)
    }

    fn parameter(&mut self, id: Id) -> Result<()> {
        if let Node::Spread(inner) = self.tree.node(id) {
            let inner = *inner;
            return self.target(inner, Some(Declared::Parameter));
        }
        self.target(id, Some(Declared::Parameter))
    }

    fn braces(&mut self) -> Result<(Vec<Id>, u32)> {
        let allows_in = replace(&mut self.allows_in, true);
        if !self.is(Sign::OpenBrace) {
            return self.unexpected();
        }
        self.advance()?;
        let body = self.body(Kind::Sign(Sign::CloseBrace))?;
        let end = self.token.end;
        self.allows_in = allows_in;
        self.close_body()?;
        Ok((body, end))
    }

    fn close_body(&mut self) -> Result<()> {
        let inner_strict = self.context.is_strict;
        if let Some(outer) = self.outer.last() {
            self.context.is_strict = outer.is_strict;
        }
        self.advance()?;
        self.context.is_strict = inner_strict;
        Ok(())
    }

    pub(super) fn body(&mut self, end: Kind) -> Result<Vec<Id>> {
        let mut body = Vec::new();
        let mut may_direct = true;
        let mut old_octal = None;
        while self.token.kind != end {
            let token = self.token;
            let statement = self.item_statement()?;
            if may_direct {
                let is_text = matches!(token.kind, Kind::Text(_))
                    && matches!(self.tree.node(statement), Node::Expression(id)
                        if matches!(self.tree.node(*id), Node::Text(_)));
                may_direct = is_text;
                if is_text && token.is_old_octal {
                    old_octal = Some(token.start);
                }
                if token.kind == Kind::Text(names::USE_STRICT)
                    && is_text
                    && !token.has_escape
                    && token.end - token.start == 12
                {
                    if !self.context.is_simple {
                        return self.problem_at("Illegal 'use strict' directive", token.start);
                    }
                    self.context.is_strict = true;
                    self.refuse_octal()?;
                    if let Some(place) = old_octal {
                        return self.problem_at(OCTAL, place);
                    }
                }
            }
            body.push(statement);
        }
        Ok(body)
    }

    fn rest_of_function(&mut self, heading: &Heading) -> Result<DraftId> {
        let size = self.tree.size();
        let scope = self.tree.open(Some(self.scope));
        self.enter(heading, scope, size);
        self.context.is_in_parameters = heading.is_async || heading.is_generator;
        let allows_in = replace(&mut self.allows_in, true);
        let cover = self.cover.take();
        self.expect(Sign::OpenParen)?;
        let mut parameters = Vec::new();
        while !self.is(Sign::CloseParen) {
            let place = self.token.start;
            let is_rest = self.eat(Sign::Spread)?;
            let mut parameter = self.binding_target(Declared::Parameter)?;
            if !is_rest && self.eat(Sign::Is)? {
                let other = self.value()?;
                parameter = self.node(Node::Assign(parameter, other), place);
            }
            if is_rest {
                parameter = self.node(Node::Spread(parameter), place);
            }
            parameters.push(parameter);
            if !self.is(Sign::CloseParen) {
                if is_rest {
                    return self.unexpected();
                }
                self.expect(Sign::Comma)?;
            }
        }
        self.advance()?;
        let is_right = match heading.access {
            Access::Plain => true,
            Access::Getter => parameters.is_empty(),
            Access::Setter => {
                parameters.len() == 1 && !matches!(self.tree.node(parameters[0]), Node::Spread(_))
            }
        };
        if !is_right {
            return self.problem("A getter or setter has the wrong number of parameters");
        }
        self.context.is_in_parameters = false;
        self.context.is_simple = self.are_simple(&parameters);
        let (body, end) = self.braces()?;
        self.check_names(heading, &parameters)?;
        self.allows_in = allows_in;
        self.cover = cover;
        self.leave(heading, &parameters, &body, end)
    }

    fn check_names(&self, heading: &Heading, parameters: &[Id]) -> Result<()> {
        let allows_double = !self.context.is_strict
            && self.context.is_simple
            && heading.kind == FunctionKind::Plain;
        if let Some(place) = self.context.double.filter(|_| !allows_double) {
            return self.problem_at("Duplicate parameter name", place);
        }
        if !self.context.is_strict {
            return Ok(());
        }
        let names = parameters
            .iter()
            .filter_map(|id| match self.tree.node(*id) {
                Node::Name(name) => Some(*name),
                _ => None,
            });
        let is_wrong =
            |name: Atom| matches!(name, names::EVAL | names::ARGUMENTS) || self.is_reserved(name);
        if names.chain(heading.name).any(is_wrong) {
            return self.problem_at("Unexpected name in strict mode", heading.start);
        }
        Ok(())
    }

    pub(super) fn method(
        &mut self,
        kind: FunctionKind,
        (is_async, is_generator): (bool, bool),
        access: Access,
        start: u32,
    ) -> Result<DraftId> {
        self.deeper(|parser| {
            parser.rest_of_function(&Heading {
                kind,
                is_async,
                is_generator,
                name: None,
                own_name: None,
                access,
                start,
            })
        })
    }

    pub(super) fn async_function(&mut self) -> Result<Option<Id>> {
        let next = self.peek()?;
        if next.is_on_new_line {
            return Ok(None);
        }
        if next.kind == Kind::Word(Word::Function) {
            return self.function_expression(true).map(Some);
        }
        if next.kind != Kind::Sign(Sign::OpenParen) {
            return Ok(None);
        }
        let old = (self.lexer, self.token, self.last_end);
        let mark = self.mark();
        self.advance()?;
        self.advance()?;
        let cover = self.cover.take();
        let (items, _) = self.covered()?;
        if self.is(Sign::Arrow) && !self.token.is_on_new_line {
            self.cover = cover;
            return self.arrow(&mark, &items, true).map(Some);
        }
        self.cover = cover;
        (self.lexer, self.token, self.last_end) = old;
        self.tree.shrink(mark.size);
        self.tree.scope_mut(self.scope).drafts.truncate(mark.drafts);
        Ok(None)
    }

    pub(super) fn function_expression(&mut self, is_async: bool) -> Result<Id> {
        let start = self.token.start;
        if is_async {
            self.advance()?;
        }
        self.advance()?;
        let is_generator = self.eat(Sign::Times)?;
        let own_name = match self.token.kind {
            Kind::Name(name) => {
                let is_wrong = match name {
                    names::AWAIT => is_async || self.is_in_module(),
                    names::YIELD => is_generator || self.context.is_strict,
                    _ => self.is_reserved(name),
                };
                if is_wrong {
                    return self.unexpected();
                }
                self.advance()?;
                Some(name)
            }
            _ => None,
        };
        let heading = Heading {
            kind: FunctionKind::Plain,
            is_async,
            is_generator,
            name: own_name,
            own_name,
            access: Access::Plain,
            start,
        };
        let draft = self.deeper(|parser| parser.rest_of_function(&heading))?;
        Ok(self.node(Node::Function(draft), start))
    }

    pub(super) fn function_statement(&mut self, is_default: bool) -> Result<Id> {
        let start = self.token.start;
        let is_async = self.eat_name(names::ASYNC)?;
        self.advance()?;
        let is_generator = self.eat(Sign::Times)?;
        let place = self.token.start;
        let name = if is_default && self.is(Sign::OpenParen) {
            names::MODULE_DEFAULT
        } else {
            self.binding_name()?
        };
        let heading = Heading {
            kind: FunctionKind::Plain,
            is_async,
            is_generator,
            name: Some(if name == names::MODULE_DEFAULT {
                names::DEFAULT
            } else {
                name
            }),
            own_name: None,
            access: Access::Plain,
            start,
        };
        let is_inner = self.scope != self.context.scope;
        let is_plain = !is_async && !is_generator;
        let here = self.tree.scope_mut(self.scope);
        let is_taken = here.find(name).is_some() && (!is_plain || here.fixed.contains(&name));
        if is_inner && is_taken {
            return self.problem_at("Identifier has already been declared", place);
        }
        if !is_plain {
            here.fixed.insert(name);
        }
        self.declare(name, Declared::Function, place)?;
        let also_outside =
            is_inner && !self.context.is_strict && is_plain && self.declares_outside(name);
        let function = self.deeper(|parser| parser.rest_of_function(&heading))?;
        let node = Node::DeclareFunction {
            name,
            function,
            also_outside,
        };
        let id = self.node(node, start);
        self.tree.scope_mut(self.scope).functions.push(id);
        Ok(id)
    }

    fn declares_outside(&mut self, name: Atom) -> bool {
        let function = self.context.scope;
        let mut scope = self.tree.scope(self.scope).parent;
        while let Some(here) = scope {
            let found = self.tree.scope(here);
            if here == function {
                break;
            }
            if found.find(name).is_some() {
                return false;
            }
            scope = found.parent;
        }
        let here = self.tree.scope_mut(function);
        if let Some(found) = here.find(name) {
            matches!(
                here.bindings[found].declared,
                Declared::Var | Declared::Function
            )
        } else {
            here.add(name, Declared::Var);
            true
        }
    }

    pub(super) fn binding_target(&mut self, declared: Declared) -> Result<Id> {
        let place = self.token.start;
        if self.is(Sign::OpenBracket) || self.is(Sign::OpenBrace) {
            let old = self.cover.take();
            let pattern = self.primary_pattern()?;
            self.cover = old;
            self.target(pattern, Some(declared))?;
            return Ok(pattern);
        }
        if self.token.has_escape
            && let Kind::Word(_) = self.token.kind
        {
            return self.unexpected();
        }
        let name = self.binding_name()?;
        self.declare(name, declared, place)?;
        Ok(self.node(Node::Name(name), place))
    }

    pub(super) fn target(&mut self, id: Id, declared: Option<Declared>) -> Result<()> {
        let place = self.tree.place(id);
        let inner: Vec<Id> = match self.tree.node(id) {
            Node::Array(items) => {
                let last = items.len();
                let is_wrong = items.iter().enumerate().any(|(at, item)| {
                    let Node::Spread(inner) = self.tree.node(*item) else {
                        return false;
                    };
                    at + 1 < last || matches!(self.tree.node(*inner), Node::Assign(..))
                });
                if is_wrong || self.closed.contains(&place) {
                    return self.problem_at("Rest element must be last element", place);
                }
                items.to_vec()
            }
            Node::Object(properties) => {
                let properties = properties.clone();
                if self.closed.contains(&place) {
                    return self.problem_at("Rest element must be last element", place);
                }
                let last = properties.len();
                for (at, property) in properties.iter().enumerate() {
                    match property {
                        Property::Short { place, .. } => self.target(*place, declared)?,
                        Property::Value { value, .. } | Property::Prototype(value) => {
                            self.target(*value, declared)?;
                        }
                        Property::Spread(value) if at + 1 == last => {
                            if !matches!(self.tree.node(*value), Node::Name(_))
                                && declared.is_some()
                            {
                                return self.problem_at("Wrong rest element", place);
                            }
                            self.simple_target(*value)?;
                            self.declare_name(*value, declared)?;
                        }
                        _ => return self.problem_at("Invalid destructuring target", place),
                    }
                }
                return Ok(());
            }
            Node::Assign(target, _) | Node::Spread(target) => Vec::from([*target]),
            Node::Gap => return Ok(()),
            Node::Parens(inner)
                if declared.is_none()
                    && matches!(self.tree.node(*inner), Node::Array(_) | Node::Object(_)) =>
            {
                return self.problem_at("Invalid destructuring target", place);
            }
            _ => {
                if declared.is_some() && !matches!(self.tree.node(id), Node::Name(_)) {
                    return self.problem_at("Invalid destructuring target", place);
                }
                self.simple_target(id)?;
                return self.declare_name(id, declared);
            }
        };
        for item in inner {
            self.target(item, declared)?;
        }
        Ok(())
    }

    fn declare_name(&mut self, id: Id, declared: Option<Declared>) -> Result<()> {
        if let (Node::Name(name), Some(declared)) = (self.tree.node(id), declared) {
            let name = *name;
            let place = self.tree.place(id);
            if self.is_reserved(name) {
                return self.problem_at("Unexpected reserved word", place);
            }
            self.declare(name, declared, place)?;
        }
        Ok(())
    }

    pub(super) fn simple_target(&self, id: Id) -> Result<()> {
        match self.tree.node(id) {
            Node::Name(names::EVAL | names::ARGUMENTS) if self.context.is_strict => {
                self.problem("Unexpected eval or arguments in strict mode")
            }
            Node::Name(_)
            | Node::Member(..)
            | Node::Item(..)
            | Node::Private(..)
            | Node::SuperMember(_)
            | Node::SuperItem(_) => Ok(()),
            Node::Parens(inner) => self.simple_target(*inner),
            _ => self.problem_at("Invalid assignment target", self.tree.place(id)),
        }
    }
}
