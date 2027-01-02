use super::{Label, Parser, Result};
use crate::atoms::Atom;
use crate::draft::Kind as FunctionKind;
use crate::lexer::{Kind, Sign, Word};
use crate::names;
use crate::tree::{Declared, Each, Id, Loop, Node, Switch, Try, Walk};
use alloc::boxed::Box;
use alloc::vec::Vec;

const LOOP: &str = "Illegal continue statement";

impl Parser<'_> {
    fn starts_let(&mut self) -> Result<bool> {
        if !self.is_name(names::LET) {
            return Ok(false);
        }
        let next = self.peek()?;
        Ok(match next.kind {
            Kind::Name(_) | Kind::Sign(Sign::OpenBracket | Sign::OpenBrace) => true,
            Kind::Word(word) => !matches!(word, Word::In | Word::Instanceof),
            _ => false,
        })
    }

    fn starts_async_function(&mut self) -> Result<bool> {
        if !self.is_name(names::ASYNC) {
            return Ok(false);
        }
        let next = self.peek()?;
        Ok(next.kind == Kind::Word(Word::Function) && !next.is_on_new_line)
    }

    pub(super) fn item_statement(&mut self) -> Result<Id> {
        let place = self.token.start;
        match self.token.kind {
            Kind::Word(Word::Function) => return self.function_statement(false),
            Kind::Word(Word::Class) => return self.class_statement(false),
            Kind::Word(Word::Const) => {
                self.advance()?;
                let node = self.declarations(Declared::Constant)?;
                self.end_statement()?;
                return Ok(self.node(node, place));
            }
            Kind::Word(Word::Import) => {
                let next = self.peek()?.kind;
                if !matches!(next, Kind::Sign(Sign::OpenParen | Sign::Dot)) {
                    return self.import_statement();
                }
            }
            Kind::Word(Word::Export) => return self.export_statement(),
            _ => {}
        }
        if self.starts_let()? {
            self.advance()?;
            let node = self.declarations(Declared::Let)?;
            self.end_statement()?;
            return Ok(self.node(node, place));
        }
        if self.starts_async_function()? {
            return self.function_statement(false);
        }
        self.statement()
    }

    fn declarations(&mut self, declared: Declared) -> Result<Node> {
        let mut all = Vec::new();
        loop {
            let is_pattern = self.is(Sign::OpenBrace) || self.is(Sign::OpenBracket);
            let target = self.binding_target(declared)?;
            let value = if self.eat(Sign::Is)? {
                Some(self.value()?)
            } else {
                if is_pattern || declared == Declared::Constant {
                    return self.problem("Missing initializer in declaration");
                }
                None
            };
            all.push((target, value));
            if !self.eat(Sign::Comma)? {
                return Ok(Node::Declare(declared, all.into()));
            }
        }
    }

    pub(super) fn statement(&mut self) -> Result<Id> {
        self.deeper(Self::statement_here)
    }

    fn statement_here(&mut self) -> Result<Id> {
        let place = self.token.start;
        let Kind::Word(word) = self.token.kind else {
            return self.other_statement();
        };
        if self.token.has_escape {
            return self.unexpected();
        }
        let node = match word {
            Word::Var => {
                self.advance()?;
                let node = self.declarations(Declared::Var)?;
                self.end_statement()?;
                node
            }
            Word::If => self.choice_statement()?,
            Word::For => self.for_statement()?,
            Word::While => {
                self.advance()?;
                let test = self.in_parens()?;
                let body = self.loop_body()?;
                Node::While(test, body)
            }
            Word::Do => {
                self.advance()?;
                let body = self.loop_body()?;
                if !self.eat_word(Word::While)? {
                    return self.unexpected();
                }
                let test = self.in_parens()?;
                self.eat(Sign::Semicolon)?;
                Node::DoWhile(body, test)
            }
            Word::Return => {
                if matches!(
                    self.context.kind,
                    FunctionKind::Script | FunctionKind::Module | FunctionKind::Fields
                ) {
                    return self.problem("Illegal return statement");
                }
                self.advance()?;
                let value = if self.ends_statement() {
                    None
                } else {
                    Some(self.expression()?)
                };
                self.end_statement()?;
                Node::Return(value)
            }
            Word::Break | Word::Continue => self.jump_statement(word == Word::Break)?,
            Word::Throw => {
                self.advance()?;
                if self.token.is_on_new_line {
                    return self.problem("Illegal newline after throw");
                }
                let value = self.expression()?;
                self.end_statement()?;
                Node::Throw(value)
            }
            Word::Try => self.try_statement()?,
            Word::Switch => self.switch_statement()?,
            Word::Debugger => {
                self.advance()?;
                self.end_statement()?;
                Node::Empty
            }
            Word::With => self.with_statement()?,
            Word::Function | Word::Class | Word::Const | Word::Export => return self.unexpected(),
            _ => return self.other_statement(),
        };
        Ok(self.node(node, place))
    }

    const fn ends_statement(&self) -> bool {
        self.token.is_on_new_line
            || matches!(
                self.token.kind,
                Kind::End | Kind::Sign(Sign::Semicolon | Sign::CloseBrace)
            )
    }

    fn other_statement(&mut self) -> Result<Id> {
        let place = self.token.start;
        match self.token.kind {
            Kind::Sign(Sign::OpenBrace) => return self.block(),
            Kind::Sign(Sign::Semicolon) => {
                self.advance()?;
                return Ok(self.node(Node::Empty, place));
            }
            Kind::Name(name) if !self.is_reserved(name) => {
                if self.peek()?.kind == Kind::Sign(Sign::Colon) {
                    return self.labelled(name);
                }
                if name == names::LET && self.peek()?.kind == Kind::Sign(Sign::OpenBracket) {
                    return self.unexpected();
                }
            }
            _ => {}
        }
        if self.starts_async_function()? {
            return self.unexpected();
        }
        let value = self.expression()?;
        self.end_statement()?;
        Ok(self.node(Node::Expression(value), place))
    }

    fn labelled(&mut self, name: Atom) -> Result<Id> {
        let place = self.token.start;
        self.advance()?;
        self.advance()?;
        if self.context.labels.iter().any(|(known, _)| *known == name) {
            return self.problem("Label has already been declared");
        }
        let mut ahead = self.lexer;
        let mut token = self.token;
        while let Kind::Name(_) = token.kind {
            if ahead.next(self.atoms)?.kind != Kind::Sign(Sign::Colon) {
                break;
            }
            token = ahead.next(self.atoms)?;
        }
        let is_function = self.is_word(Word::Function);
        if is_function && self.peek()?.kind == Kind::Sign(Sign::Times) {
            return self.unexpected();
        }
        let is_loop = matches!(token.kind, Kind::Word(Word::For | Word::While | Word::Do));
        let label = if is_loop { Label::Loop } else { Label::Other };
        self.context.labels.push((name, label));
        let body = if is_function && !self.context.is_strict {
            self.function_statement(false)?
        } else {
            self.statement()?
        };
        self.context.labels.pop();
        Ok(self.node(Node::Label(name, body), place))
    }

    pub(super) fn block(&mut self) -> Result<Id> {
        let place = self.token.start;
        self.expect(Sign::OpenBrace)?;
        let (scope, body) = self.in_scope(Self::block_body)?;
        Ok(self.node(Node::Block(scope, body.into()), place))
    }

    fn block_body(&mut self) -> Result<Vec<Id>> {
        let mut body = Vec::new();
        while !self.eat(Sign::CloseBrace)? {
            body.push(self.item_statement()?);
        }
        Ok(body)
    }

    fn in_parens(&mut self) -> Result<Id> {
        self.expect(Sign::OpenParen)?;
        let value = self.expression()?;
        self.expect(Sign::CloseParen)?;
        Ok(value)
    }

    fn inner_statement(&mut self) -> Result<Id> {
        if self.is_word(Word::Function) && !self.context.is_strict {
            let place = self.token.start;
            if self.peek()?.kind == Kind::Sign(Sign::Times) {
                return self.unexpected();
            }
            let (scope, body) = self.in_scope(|parser| parser.function_statement(false))?;
            return Ok(self.node(Node::Block(scope, Box::new([body])), place));
        }
        self.only_statement()
    }

    fn only_statement(&mut self) -> Result<Id> {
        let body = self.statement()?;
        let mut inner = body;
        while let Node::Label(_, next) = self.tree.node(inner) {
            inner = *next;
        }
        if matches!(self.tree.node(inner), Node::DeclareFunction { .. }) {
            return self.problem("A function can not be declared here");
        }
        Ok(body)
    }

    fn choice_statement(&mut self) -> Result<Node> {
        self.advance()?;
        let test = self.in_parens()?;
        let yes = self.inner_statement()?;
        let no = if self.eat_word(Word::Else)? {
            Some(self.inner_statement()?)
        } else {
            None
        };
        Ok(Node::If(test, yes, no))
    }

    fn with_statement(&mut self) -> Result<Node> {
        if self.context.is_strict {
            return self.problem("'with' statements are not allowed in strict mode");
        }
        self.advance()?;
        let value = self.in_parens()?;
        let name = self.hidden_name();
        self.tree.has_with = true;
        let (scope, body) = self.in_scope(|parser| {
            let here = parser.tree.scope_mut(parser.scope);
            here.add(name, Declared::Hidden);
            here.with = Some(name);
            parser.only_statement()
        })?;
        Ok(Node::With(value, scope, body))
    }

    fn loop_body(&mut self) -> Result<Id> {
        self.context.loops += 1;
        self.context.breaks += 1;
        let body = self.only_statement()?;
        self.context.loops -= 1;
        self.context.breaks -= 1;
        Ok(body)
    }

    fn jump_statement(&mut self, is_break: bool) -> Result<Node> {
        let token = self.advance()?;
        let label = match self.token.kind {
            Kind::Name(name) if !self.token.is_on_new_line => {
                let found = self.context.labels.iter().find(|(known, _)| *known == name);
                match found {
                    None => return self.problem("Undefined label"),
                    Some((_, Label::Other)) if !is_break => return self.problem(LOOP),
                    Some(_) => {}
                }
                self.advance()?;
                Some(name)
            }
            _ => None,
        };
        self.end_statement()?;
        if is_break {
            if label.is_none() && self.context.breaks == 0 {
                return self.problem_at("Illegal break statement", token.start);
            }
            return Ok(Node::Break(label));
        }
        if label.is_none() && self.context.loops == 0 {
            return self.problem_at(LOOP, token.start);
        }
        Ok(Node::Continue(label))
    }

    fn try_statement(&mut self) -> Result<Node> {
        self.advance()?;
        let body = self.block()?;
        let (mut caught, mut handler) = (None, None);
        let mut scope = self.scope;
        if self.eat_word(Word::Catch)? {
            let inner = self.in_scope(|parser| {
                let mut caught = None;
                if parser.eat(Sign::OpenParen)? {
                    let is_name = matches!(parser.token.kind, Kind::Name(_));
                    let declared = if is_name {
                        Declared::Caught
                    } else {
                        Declared::Let
                    };
                    caught = Some(parser.binding_target(declared)?);
                    parser.expect(Sign::CloseParen)?;
                }
                let place = parser.token.start;
                parser.expect(Sign::OpenBrace)?;
                let taken: Vec<Atom> = {
                    let here = parser.tree.scope(parser.scope);
                    here.bindings.iter().map(|binding| binding.name).collect()
                };
                let (inner, body) = parser.in_scope(Self::block_body)?;
                let here = parser.tree.scope(inner);
                if taken.iter().any(|name| here.find(*name).is_some()) {
                    return parser.problem_at("Identifier has already been declared", place);
                }
                Ok((caught, parser.node(Node::Block(inner, body.into()), place)))
            })?;
            scope = inner.0;
            caught = inner.1.0;
            handler = Some(inner.1.1);
        }
        let at_end = if self.eat_word(Word::Finally)? {
            Some(self.block()?)
        } else {
            None
        };
        if handler.is_none() && at_end.is_none() {
            return self.problem("Missing catch or finally after try");
        }
        Ok(Node::Try(Box::new(Try {
            body,
            scope,
            caught,
            handler,
            at_end,
        })))
    }

    fn switch_statement(&mut self) -> Result<Node> {
        self.advance()?;
        let value = self.in_parens()?;
        self.expect(Sign::OpenBrace)?;
        self.context.breaks += 1;
        let (scope, cases) = self.in_scope(|parser| {
            let mut cases = Vec::new();
            let mut has_default = false;
            while !parser.eat(Sign::CloseBrace)? {
                let test = if parser.eat_word(Word::Case)? {
                    Some(parser.expression()?)
                } else if parser.eat_word(Word::Default)? && !has_default {
                    has_default = true;
                    None
                } else {
                    return parser.unexpected();
                };
                parser.expect(Sign::Colon)?;
                let mut body = Vec::new();
                while !parser.is(Sign::CloseBrace)
                    && !parser.is_word(Word::Case)
                    && !parser.is_word(Word::Default)
                {
                    body.push(parser.item_statement()?);
                }
                cases.push((test, body.into()));
            }
            Ok(cases)
        })?;
        self.context.breaks -= 1;
        self.tree.scope_mut(scope).is_switch = true;
        Ok(Node::Switch(Box::new(Switch {
            scope,
            value,
            cases,
        })))
    }

    fn for_statement(&mut self) -> Result<Node> {
        self.advance()?;
        let is_async = self.context.is_async && self.eat_name(names::AWAIT)?;
        self.expect(Sign::OpenParen)?;
        let (scope, mut node) = self.in_scope(|parser| parser.for_head(is_async))?;
        match &mut node {
            Node::For(here) => here.scope = scope,
            Node::ForEach(here) => here.scope = scope,
            _ => {}
        }
        Ok(node)
    }

    fn for_head(&mut self, is_async: bool) -> Result<Node> {
        let place = self.token.start;
        let is_let = self.starts_let()?;
        let declared = match self.token.kind {
            Kind::Word(Word::Var) => Some(Declared::Var),
            Kind::Word(Word::Const) => Some(Declared::Constant),
            _ if is_let => Some(Declared::Let),
            _ => None,
        };
        let scope = self.scope;
        if let Some(declared) = declared {
            self.advance()?;
            self.allows_in = false;
            let target = self.binding_target(declared)?;
            if let Some(each) = self.each(is_async) {
                self.allows_in = true;
                return self.for_each(each, Some(declared), target);
            }
            let is_pattern = !matches!(self.tree.node(target), Node::Name(_));
            let value = if self.eat(Sign::Is)? {
                Some(self.value()?)
            } else {
                None
            };
            if let (Some(value), Declared::Var, true) = (value, declared, self.is_word(Word::In))
                && !self.context.is_strict
                && !is_pattern
            {
                self.allows_in = true;
                let pair = Box::new([(target, Some(value))]);
                let start = self.node(Node::Declare(declared, pair), place);
                let walk = self.for_each(Each::Keys, Some(declared), target)?;
                let walk = self.node(walk, place);
                return Ok(Node::Block(scope, Box::new([start, walk])));
            }
            if value.is_none() && (is_pattern || declared == Declared::Constant) {
                return self.problem("Missing initializer in declaration");
            }
            let mut all = Vec::from([(target, value)]);
            if self.eat(Sign::Comma)?
                && let Node::Declare(_, rest) = self.declarations(declared)?
            {
                all.extend(rest);
            }
            self.allows_in = true;
            let start = self.node(Node::Declare(declared, all.into()), place);
            return self.for_rest(Some(start));
        }
        if self.is(Sign::Semicolon) {
            return self.for_rest(None);
        }
        self.allows_in = false;
        let starts_async = self.is_name(names::ASYNC) && !is_async;
        let old = self.cover.take();
        let first = self.assignment()?;
        let is_lone_async = starts_async
            && self.is_name(names::OF)
            && matches!(self.tree.node(first), Node::Name(names::ASYNC));
        self.allows_in = true;
        if let Some(each) = self.each(is_async)
            && !is_lone_async
        {
            self.cover = old;
            if matches!(self.tree.node(first), Node::Assign(..)) {
                return self.problem("Invalid left-hand side in for-loop");
            }
            self.target(first, None)?;
            return self.for_each(each, None, first);
        }
        if let Some(place) = self.cover {
            return self.problem_at("Invalid shorthand property initializer", place);
        }
        self.cover = old;
        let mut start = first;
        if self.is(Sign::Comma) {
            let mut all = Vec::from([first]);
            while self.eat(Sign::Comma)? {
                self.allows_in = false;
                all.push(self.value()?);
                self.allows_in = true;
            }
            start = self.node(Node::Sequence(all.into()), place);
        }
        let start = self.node(Node::Expression(start), place);
        self.for_rest(Some(start))
    }

    fn each(&self, is_async: bool) -> Option<Each> {
        if self.is_name(names::OF) {
            return Some(if is_async {
                Each::AsyncValues
            } else {
                Each::Values
            });
        }
        (self.is_word(Word::In) && !is_async).then_some(Each::Keys)
    }

    fn for_each(&mut self, each: Each, declared: Option<Declared>, target: Id) -> Result<Node> {
        self.advance()?;
        let source = if each == Each::Keys {
            self.expression()?
        } else {
            self.value()?
        };
        self.expect(Sign::CloseParen)?;
        let body = self.loop_body()?;
        Ok(Node::ForEach(Box::new(Walk {
            scope: self.scope,
            each,
            declared,
            target,
            source,
            body,
        })))
    }

    fn for_rest(&mut self, start: Option<Id>) -> Result<Node> {
        self.expect(Sign::Semicolon)?;
        let test = if self.is(Sign::Semicolon) {
            None
        } else {
            Some(self.expression()?)
        };
        self.expect(Sign::Semicolon)?;
        let next = if self.is(Sign::CloseParen) {
            None
        } else {
            Some(self.expression()?)
        };
        self.expect(Sign::CloseParen)?;
        let body = self.loop_body()?;
        Ok(Node::For(Box::new(Loop {
            scope: self.scope,
            start,
            test,
            next,
            body,
        })))
    }
}
