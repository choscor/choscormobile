use super::{Context, Parser, Result};
use crate::atoms::Atom;
use crate::draft::Kind as FunctionKind;
use crate::lexer::{Kind, Sign, Word};
use crate::names;
use crate::parser::functions::Heading;
use crate::tree::{Access, Class, Declared, DraftId, Id, Member, Node};
use alloc::boxed::Box;
use alloc::vec::Vec;
use core::mem::replace;

#[derive(Default)]
struct Fields {
    context: Option<Context>,
    body: Vec<Id>,
    methods: Vec<Id>,
}

struct Parts {
    members: Vec<Member>,
    private_names: Vec<(Atom, bool, Access)>,
    constructor: Option<DraftId>,
    own: Fields,
    shared: Fields,
}

#[derive(Clone, Copy)]
struct Shape {
    is_static: bool,
    is_async: bool,
    is_generator: bool,
    access: Access,
    start: u32,
}

impl Shape {
    fn is_plain(self) -> bool {
        !self.is_async && !self.is_generator && self.access == Access::Plain
    }
}

const fn heading(start: u32, name: Atom) -> Heading {
    Heading {
        kind: FunctionKind::Fields,
        is_async: false,
        is_generator: false,
        name: Some(name),
        own_name: None,
        access: Access::Plain,
        start,
    }
}

impl Parser<'_> {
    pub(super) fn private_name(&mut self, name: Atom) -> Atom {
        let text = self.atoms.letters(name).text();
        self.atoms.intern(&alloc::format!("#{text}"))
    }

    pub(super) fn class_expression(&mut self) -> Result<Id> {
        self.deeper(|parser| parser.class(None))
    }

    pub(super) fn class_statement(&mut self, is_default: bool) -> Result<Id> {
        let start = self.token.start;
        let next = self.peek()?;
        let name = match next.kind {
            Kind::Name(name) => name,
            _ if is_default => names::MODULE_DEFAULT,
            _ => {
                self.advance()?;
                return self.unexpected();
            }
        };
        self.declare(name, Declared::Class, next.start)?;
        let only_name = (name == names::MODULE_DEFAULT).then_some(names::DEFAULT);
        let class = self.deeper(|parser| parser.class(only_name))?;
        Ok(self.node(Node::DeclareClass(name, class), start))
    }

    fn class(&mut self, given_name: Option<Atom>) -> Result<Id> {
        let start = self.token.start;
        self.advance()?;
        let was_strict = replace(&mut self.context.is_strict, true);
        let (scope, mut class) = self.in_scope(|parser| parser.class_here(start, given_name))?;
        self.context.is_strict = was_strict;
        class.scope = scope;
        Ok(self.node(Node::Class(Box::new(class)), start))
    }

    fn class_here(&mut self, start: u32, given_name: Option<Atom>) -> Result<Class> {
        let mut name = None;
        if let Kind::Name(_) = self.token.kind {
            let place = self.token.start;
            let own = self.binding_name()?;
            self.declare(own, Declared::Constant, place)?;
            name = Some(own);
        }
        let parent = if self.eat_word(Word::Extends)? {
            let parent = self.left_side_of_class()?;
            Some(parent)
        } else {
            None
        };
        self.expect(Sign::OpenBrace)?;
        let mut parts = Parts {
            members: Vec::new(),
            private_names: Vec::new(),
            constructor: None,
            own: Fields::default(),
            shared: Fields::default(),
        };
        while !self.is(Sign::CloseBrace) {
            if !self.eat(Sign::Semicolon)? {
                self.class_member(&mut parts, parent.is_some())?;
            }
        }
        let end = self.token.end;
        let fields = self.close_fields(parts.own, names::FIELDS)?;
        let statics = self.close_fields(parts.shared, names::STATICS)?;
        self.advance()?;
        let mut private_names: Vec<Atom> = Vec::new();
        for (name, ..) in &parts.private_names {
            if !private_names.contains(name) {
                private_names.push(*name);
            }
        }
        Ok(Class {
            name: name.or(given_name),
            scope: self.scope,
            parent,
            constructor: parts.constructor,
            members: parts.members,
            fields,
            statics,
            private_names,
            source: (start, end),
        })
    }

    fn close_fields(&mut self, mut fields: Fields, name: Atom) -> Result<Option<DraftId>> {
        let Some(mut context) = fields.context.take() else {
            return Ok(None);
        };
        let start = context.start;
        context.size = self.tree.size();
        self.scope = context.scope;
        self.outer.push(replace(&mut self.context, context));
        fields.methods.append(&mut fields.body);
        let end = self.token.end;
        self.leave(&heading(start, name), &[], &fields.methods, end)
            .map(Some)
    }

    fn in_fields<T>(
        &mut self,
        fields: &mut Fields,
        work: impl FnOnce(&mut Self, &mut Fields) -> Result<T>,
    ) -> Result<T> {
        let class_scope = self.scope;
        if let Some(context) = fields.context.take() {
            self.scope = context.scope;
            self.outer.push(replace(&mut self.context, context));
        } else {
            let scope = self.tree.open(Some(class_scope));
            let size = self.tree.size();
            self.enter(&heading(self.token.start, names::FIELDS), scope, size);
        }
        let result = work(self, fields);
        if let Some(outer) = self.outer.pop() {
            fields.context = Some(replace(&mut self.context, outer));
        }
        self.scope = class_scope;
        result
    }

    fn class_member(&mut self, parts: &mut Parts, has_parent: bool) -> Result<()> {
        let mut shape = Shape {
            is_static: false,
            is_async: false,
            is_generator: false,
            access: Access::Plain,
            start: self.token.start,
        };
        let mut name = None;
        for word in [names::STATIC, names::ASYNC, names::GET, names::SET] {
            if name.is_some() || !self.is_name(word) || word != names::STATIC && !shape.is_plain() {
                continue;
            }
            let place = self.token.start;
            self.advance()?;
            let is_block = word == names::STATIC && self.is(Sign::OpenBrace);
            let ends_here = word != names::STATIC && self.token.is_on_new_line && {
                word == names::ASYNC || self.is(Sign::Times)
            };
            if is_block {
                return self.static_block(parts);
            }
            if self.ends_key() || ends_here {
                name = Some(self.node(Node::Text(word), place));
                continue;
            }
            match word {
                names::STATIC => {
                    shape.is_static = true;
                    shape.start = self.token.start;
                }
                names::ASYNC => shape.is_async = true,
                names::GET => shape.access = Access::Getter,
                _ => shape.access = Access::Setter,
            }
        }
        if name.is_none() && shape.access == Access::Plain {
            shape.is_generator = self.eat(Sign::Times)?;
        }
        if let (None, Kind::Private(own)) = (name, self.token.kind) {
            self.advance()?;
            return self.private_member(parts, shape, own);
        }
        let key = match name {
            Some(key) => key,
            None => self.key()?,
        };
        let text = match self.tree.node(key) {
            Node::Text(text) => Some(*text),
            _ => None,
        };
        if !shape.is_plain() || self.is(Sign::OpenParen) {
            return self.class_method(parts, shape, key, text, has_parent);
        }
        let is_wrong =
            text == Some(names::CONSTRUCTOR) || shape.is_static && text == Some(names::PROTOTYPE);
        if is_wrong {
            return self.problem("Classes may not have a field with this name");
        }
        let key = if text.is_some() {
            key
        } else {
            let place = self.tree.place(key);
            let holder = self.hidden_name();
            self.declare(holder, Declared::Hidden, place)?;
            parts.members.push(Member::Key { holder, key });
            self.node(Node::Name(holder), place)
        };
        self.field(parts, shape, key)
    }

    fn field(&mut self, parts: &mut Parts, shape: Shape, key: Id) -> Result<()> {
        let fields = if shape.is_static {
            &mut parts.shared
        } else {
            &mut parts.own
        };
        self.in_fields(fields, |parser, fields| {
            let value = if parser.eat(Sign::Is)? {
                Some(parser.value()?)
            } else {
                None
            };
            let field = parser.node(Node::Field(key, value), shape.start);
            fields.body.push(field);
            Ok(())
        })?;
        self.end_statement()
    }

    fn static_block(&mut self, parts: &mut Parts) -> Result<()> {
        let (mut shared, mut block) = (core::mem::take(&mut parts.shared), None);
        self.in_fields(&mut shared, |parser, _| {
            let heading = heading(parser.token.start, names::STATICS);
            let size = parser.tree.size();
            let scope = parser.tree.open(Some(parser.scope));
            parser.enter(&heading, scope, size);
            parser.context.refuses_await = true;
            let place = parser.token.start;
            let body = parser.block()?;
            let end = parser.last_end;
            let draft = parser.leave(&heading, &[], &[body], end)?;
            let function = parser.node(Node::Function(draft), place);
            block = Some(parser.node(Node::Field(function, None), place));
            Ok(())
        })?;
        shared.body.extend(block);
        parts.shared = shared;
        Ok(())
    }

    fn class_method(
        &mut self,
        parts: &mut Parts,
        shape: Shape,
        key: Id,
        text: Option<Atom>,
        has_parent: bool,
    ) -> Result<()> {
        let is_constructor = text == Some(names::CONSTRUCTOR) && !shape.is_static;
        let mut kind = FunctionKind::Method;
        if is_constructor {
            if !shape.is_plain() || parts.constructor.is_some() {
                return self.problem("A class may only have one plain constructor");
            }
            kind = if has_parent {
                FunctionKind::ChildConstructor
            } else {
                FunctionKind::Constructor
            };
        }
        if shape.is_static && text == Some(names::PROTOTYPE) {
            return self.problem("Classes may not have a static property named 'prototype'");
        }
        let ways = (shape.is_async, shape.is_generator);
        let function = self.method(kind, ways, shape.access, shape.start)?;
        if is_constructor {
            parts.constructor = Some(function);
        } else {
            parts.members.push(Member::Method {
                key,
                function,
                access: shape.access,
                is_static: shape.is_static,
            });
        }
        Ok(())
    }

    fn private_member(&mut self, parts: &mut Parts, shape: Shape, own: Atom) -> Result<()> {
        if own == names::CONSTRUCTOR {
            return self.problem("Classes may not have a private field named '#constructor'");
        }
        let name = self.private_name(own);
        let place = shape.start;
        let other = parts
            .private_names
            .iter()
            .find(|(known, ..)| *known == name);
        match (other, shape.access) {
            (None, _) => self.declare(name, Declared::Hidden, place)?,
            (Some((_, is_static, Access::Getter)), Access::Setter)
            | (Some((_, is_static, Access::Setter)), Access::Getter)
                if *is_static == shape.is_static => {}
            _ => return self.problem("Identifier has already been declared"),
        }
        let count = parts
            .private_names
            .iter()
            .filter(|(known, ..)| *known == name);
        if count.count() > 1 {
            return self.problem("Identifier has already been declared");
        }
        parts
            .private_names
            .push((name, shape.is_static, shape.access));
        if shape.is_plain() && !self.is(Sign::OpenParen) {
            let dummy = self.node(Node::This, place);
            let key = self.node(Node::Private(dummy, name), place);
            return self.field(parts, shape, key);
        }
        let ways = (shape.is_async, shape.is_generator);
        let function = self.method(FunctionKind::Method, ways, shape.access, shape.start)?;
        let holder = self.hidden_name();
        self.declare(holder, Declared::Hidden, place)?;
        let access = shape.access;
        parts.members.push(Member::Private {
            holder,
            function,
            name,
            access,
        });
        let fields = if shape.is_static {
            &mut parts.shared
        } else {
            &mut parts.own
        };
        self.in_fields(fields, |parser, fields| {
            let node = Node::PrivateMethod {
                name,
                holder,
                access,
            };
            fields.methods.push(parser.node(node, place));
            Ok(())
        })
    }
}
