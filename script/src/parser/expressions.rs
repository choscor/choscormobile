use super::{Parser, Result};
use crate::draft::Kind as FunctionKind;
use crate::lexer::{Kind, Sign, Word};
use crate::names;
use crate::tree::{Access, Id, Node, Property, Template, Unary};
use alloc::boxed::Box;
use alloc::vec::Vec;

const fn strength(sign: Sign) -> u8 {
    match sign {
        Sign::Otherwise => 1,
        Sign::Or => 2,
        Sign::And => 3,
        Sign::BitOr => 4,
        Sign::BitXor => 5,
        Sign::BitAnd => 6,
        Sign::Equal | Sign::NotEqual | Sign::Same | Sign::NotSame => 7,
        Sign::Less | Sign::More | Sign::LessOrEqual | Sign::MoreOrEqual => WORD_STRENGTH,
        Sign::ShiftLeft | Sign::ShiftRight | Sign::ShiftRightPlain => 9,
        Sign::Plus | Sign::Minus => 10,
        Sign::Times | Sign::Divide | Sign::Rest => 11,
        Sign::Power => 12,
        _ => 0,
    }
}

const WORD_STRENGTH: u8 = 8;

const fn assigned(sign: Sign) -> Option<Sign> {
    Some(match sign {
        Sign::PlusIs => Sign::Plus,
        Sign::MinusIs => Sign::Minus,
        Sign::TimesIs => Sign::Times,
        Sign::DivideIs => Sign::Divide,
        Sign::RestIs => Sign::Rest,
        Sign::PowerIs => Sign::Power,
        Sign::ShiftLeftIs => Sign::ShiftLeft,
        Sign::ShiftRightIs => Sign::ShiftRight,
        Sign::ShiftRightPlainIs => Sign::ShiftRightPlain,
        Sign::BitAndIs => Sign::BitAnd,
        Sign::BitOrIs => Sign::BitOr,
        Sign::BitXorIs => Sign::BitXor,
        Sign::AndIs => Sign::And,
        Sign::OrIs => Sign::Or,
        Sign::OtherwiseIs => Sign::Otherwise,
        _ => return None,
    })
}

impl Parser<'_> {
    pub(super) fn expression(&mut self) -> Result<Id> {
        let place = self.token.start;
        let first = self.value()?;
        if !self.is(Sign::Comma) {
            return Ok(first);
        }
        let mut all = Vec::from([first]);
        while self.eat(Sign::Comma)? {
            all.push(self.value()?);
        }
        Ok(self.node(Node::Sequence(all.into()), place))
    }

    pub(super) fn expression_with_in(&mut self) -> Result<Id> {
        let old = core::mem::replace(&mut self.allows_in, true);
        let result = self.expression();
        self.allows_in = old;
        result
    }

    pub(super) fn value(&mut self) -> Result<Id> {
        let old = self.cover.take();
        let value = self.assignment()?;
        if let Some(place) = self.cover {
            return self.problem_at("Invalid shorthand property initializer", place);
        }
        self.cover = old;
        Ok(value)
    }

    fn with_in<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let old = core::mem::replace(&mut self.allows_in, true);
        let result = work(self);
        self.allows_in = old;
        result
    }

    pub(super) fn assignment(&mut self) -> Result<Id> {
        self.deeper(Self::assignment_here)
    }

    fn assignment_here(&mut self) -> Result<Id> {
        let place = self.token.start;
        if self.is_name(names::YIELD) && self.context.is_generator {
            return self.yielded();
        }
        if let Some(arrow) = self.plain_arrow()? {
            return Ok(arrow);
        }
        let old = self.cover.take();
        let left = self.choice()?;
        if matches!(self.tree.node(left), Node::Function(_)) && self.last_was_arrow(left) {
            self.cover = old;
            return Ok(left);
        }
        let Kind::Sign(sign) = self.token.kind else {
            self.cover = self.cover.or(old);
            return Ok(left);
        };
        if sign == Sign::Is {
            self.advance()?;
            self.cover = None;
            self.target(left, None)?;
            let right = self.value()?;
            self.cover = old;
            return Ok(self.node(Node::Assign(left, right), place));
        }
        if let Some(sign) = assigned(sign) {
            self.advance()?;
            self.simple_target(left)?;
            let right = self.value()?;
            self.cover = old;
            return Ok(self.node(Node::AssignBy(sign, left, right), place));
        }
        self.cover = self.cover.or(old);
        Ok(left)
    }

    fn last_was_arrow(&self, id: Id) -> bool {
        let Node::Function(draft) = self.tree.node(id) else {
            return false;
        };
        let draft = self.drafts[draft.0 as usize].as_ref();
        draft.is_some_and(|draft| draft.kind == FunctionKind::Arrow)
    }

    fn yielded(&mut self) -> Result<Id> {
        let place = self.token.start;
        if self.context.is_in_parameters {
            return self.problem("Yield expression not allowed in formal parameter");
        }
        self.seen.pause = Some(place);
        self.advance()?;
        if self.token.is_on_new_line {
            return Ok(self.node(Node::Yield(None), place));
        }
        if self.eat(Sign::Times)? {
            let value = self.value()?;
            return Ok(self.node(Node::YieldAll(value), place));
        }
        let ends = matches!(
            self.token.kind,
            Kind::End
                | Kind::Word(Word::In)
                | Kind::Sign(
                    Sign::CloseBrace
                        | Sign::CloseBracket
                        | Sign::CloseParen
                        | Sign::Colon
                        | Sign::Comma
                        | Sign::Semicolon
                )
        );
        let value = if ends { None } else { Some(self.value()?) };
        Ok(self.node(Node::Yield(value), place))
    }

    fn choice(&mut self) -> Result<Id> {
        let place = self.token.start;
        let test = self.binary(0)?;
        if !self.is(Sign::Question) || self.last_was_arrow(test) {
            return Ok(test);
        }
        self.advance()?;
        let yes = self.with_in(Self::value)?;
        self.expect(Sign::Colon)?;
        let no = self.value()?;
        Ok(self.node(Node::Choice(test, yes, no), place))
    }

    fn binary(&mut self, least: u8) -> Result<Id> {
        let place = self.token.start;
        let mut left = if let Kind::Private(name) = self.token.kind {
            self.advance()?;
            if !self.is_word(Word::In) || least >= WORD_STRENGTH || !self.allows_in {
                return self.unexpected();
            }
            self.advance()?;
            let holder = self.binary(WORD_STRENGTH)?;
            self.refuse_arrow(holder)?;
            let name = self.private_name(name);
            self.node(Node::PrivateIn(name, holder), place)
        } else {
            self.unary()?
        };
        if self.last_was_arrow(left) {
            return Ok(left);
        }
        loop {
            let (strength, sign) = match self.token.kind {
                Kind::Sign(sign) => (strength(sign), Some(sign)),
                Kind::Word(Word::In) if self.allows_in => (WORD_STRENGTH, None),
                Kind::Word(Word::Instanceof) => (WORD_STRENGTH, None),
                _ => (0, None),
            };
            if strength <= least || strength == 0 {
                return Ok(left);
            }
            let word = self.advance()?.kind;
            if sign == Some(Sign::Power) {
                if matches!(self.tree.node(left), Node::Unary(..) | Node::Await(_)) {
                    return self.problem("A sign before a power needs parentheses");
                }
                let right = self.deeper(|parser| parser.binary(strength - 1))?;
                self.refuse_arrow(right)?;
                left = self.node(Node::Binary(Sign::Power, left, right), place);
                continue;
            }
            let right = self.deeper(|parser| parser.binary(strength))?;
            self.refuse_arrow(right)?;
            left = match sign {
                Some(sign @ (Sign::And | Sign::Or | Sign::Otherwise)) => {
                    self.check_mixed(sign, left, right)?;
                    self.node(Node::Either(sign, left, right), place)
                }
                Some(sign) => self.node(Node::Binary(sign, left, right), place),
                None if word == Kind::Word(Word::In) => self.node(Node::In(left, right), place),
                None => self.node(Node::InstanceOf(left, right), place),
            };
        }
    }

    fn refuse_arrow(&self, id: Id) -> Result<()> {
        if self.last_was_arrow(id) {
            return self.problem("Malformed arrow function");
        }
        Ok(())
    }

    fn check_mixed(&self, sign: Sign, left: Id, right: Id) -> Result<()> {
        let clashes = |id| match self.tree.node(id) {
            Node::Either(other, ..) => (sign == Sign::Otherwise) != (*other == Sign::Otherwise),
            _ => false,
        };
        if clashes(left) || clashes(right) {
            return self.problem("?? needs parentheses next to || and &&");
        }
        Ok(())
    }

    fn unary(&mut self) -> Result<Id> {
        let place = self.token.start;
        let sign = match self.token.kind {
            Kind::Sign(Sign::Minus) => Unary::Minus,
            Kind::Sign(Sign::Plus) => Unary::Plus,
            Kind::Sign(Sign::Not) => Unary::Not,
            Kind::Sign(Sign::BitNot) => Unary::BitNot,
            Kind::Word(Word::Typeof) => Unary::TypeOf,
            Kind::Word(Word::Void) => Unary::Void,
            Kind::Word(Word::Delete) => Unary::Delete,
            Kind::Sign(sign @ (Sign::PlusPlus | Sign::MinusMinus)) => {
                self.advance()?;
                let target = self.deeper(Self::unary)?;
                self.simple_target(target)?;
                let node = Node::Change {
                    target,
                    is_up: sign == Sign::PlusPlus,
                    is_first: true,
                };
                return Ok(self.node(node, place));
            }
            Kind::Name(names::AWAIT) if self.context.is_async && !self.token.has_escape => {
                if self.context.is_in_parameters || self.context.kind == FunctionKind::Fields {
                    return self.unexpected();
                }
                self.seen.pause = Some(place);
                self.advance()?;
                let value = self.deeper(Self::unary)?;
                self.refuse_arrow(value)?;
                return Ok(self.node(Node::Await(value), place));
            }
            _ => return self.postfix(),
        };
        self.advance()?;
        let value = self.deeper(Self::unary)?;
        self.refuse_arrow(value)?;
        if sign == Unary::Delete {
            let mut inner = value;
            while let Node::Parens(next) = self.tree.node(inner) {
                inner = *next;
            }
            match self.tree.node(inner) {
                Node::Name(_) if self.context.is_strict => {
                    return self.problem("Delete of an unqualified identifier in strict mode");
                }
                Node::Private(..) => return self.problem("Private fields can not be deleted"),
                _ => {}
            }
        }
        if let (Unary::Minus, Node::Number(number)) = (sign, self.tree.node(value)) {
            let number = -*number;
            let inner = self.node(Node::Number(number), place);
            return Ok(if self.is(Sign::Power) {
                self.node(Node::Unary(Unary::Plus, inner), place)
            } else {
                inner
            });
        }
        Ok(self.node(Node::Unary(sign, value), place))
    }

    fn postfix(&mut self) -> Result<Id> {
        let place = self.token.start;
        let target = self.left_side()?;
        let is_up = self.is(Sign::PlusPlus);
        if (is_up || self.is(Sign::MinusMinus)) && !self.token.is_on_new_line {
            self.simple_target(target)?;
            self.advance()?;
            let node = Node::Change {
                target,
                is_up,
                is_first: false,
            };
            return Ok(self.node(node, place));
        }
        Ok(target)
    }

    fn left_side(&mut self) -> Result<Id> {
        let place = self.token.start;
        let mut value = match self.token.kind {
            Kind::Word(Word::New) => self.new_object()?,
            Kind::Word(Word::Super) => self.parent_use()?,
            Kind::Word(Word::Import) => self.import_use()?,
            _ => self.primary()?,
        };
        if self.last_was_arrow(value) {
            return Ok(value);
        }
        let mut is_chain = false;
        loop {
            let at = self.token.start;
            match self.token.kind {
                Kind::Sign(Sign::Maybe) => {
                    self.advance()?;
                    is_chain = true;
                    let start = self.node(Node::Maybe(value), at);
                    value = match self.token.kind {
                        Kind::Sign(Sign::OpenParen) => {
                            let values = self.arguments()?;
                            self.node(Node::Call(start, values), at)
                        }
                        Kind::Sign(Sign::OpenBracket) => self.item(start)?,
                        Kind::Template { .. } => return self.unexpected(),
                        _ => self.member(start)?,
                    };
                }
                Kind::Sign(Sign::Dot) => {
                    self.advance()?;
                    value = self.member(value)?;
                }
                Kind::Sign(Sign::OpenBracket) => value = self.item(value)?,
                Kind::Sign(Sign::OpenParen) => {
                    let values = self.arguments()?;
                    value = self.node(Node::Call(value, values), at);
                }
                Kind::Template { .. } if is_chain => return self.unexpected(),
                Kind::Template { .. } => value = self.template(Some(value))?,
                _ => break,
            }
        }
        if is_chain {
            value = self.node(Node::Chain(value), place);
        }
        Ok(value)
    }

    pub(super) fn left_side_of_class(&mut self) -> Result<Id> {
        let parent = self.left_side()?;
        self.refuse_arrow(parent)?;
        Ok(parent)
    }

    pub(super) fn primary_pattern(&mut self) -> Result<Id> {
        self.primary()
    }

    fn member(&mut self, holder: Id) -> Result<Id> {
        let place = self.token.start;
        if let Kind::Private(name) = self.token.kind {
            self.advance()?;
            let name = self.private_name(name);
            return Ok(self.node(Node::Private(holder, name), place));
        }
        let name = self.property_name()?;
        Ok(self.node(Node::Member(holder, name), place))
    }

    fn item(&mut self, holder: Id) -> Result<Id> {
        let place = self.token.start;
        self.expect(Sign::OpenBracket)?;
        let key = self.expression_with_in()?;
        self.expect(Sign::CloseBracket)?;
        if let Node::Text(name) = self.tree.node(key)
            && name.index().is_none()
        {
            let name = *name;
            return Ok(self.node(Node::Member(holder, name), place));
        }
        Ok(self.node(Node::Item(holder, key), place))
    }

    pub(super) fn arguments(&mut self) -> Result<Box<[Id]>> {
        self.expect(Sign::OpenParen)?;
        let mut values = Vec::new();
        while !self.is(Sign::CloseParen) {
            let place = self.token.start;
            let value = if self.eat(Sign::Spread)? {
                let value = self.with_in(Self::value)?;
                self.node(Node::Spread(value), place)
            } else {
                self.with_in(Self::value)?
            };
            values.push(value);
            if !self.is(Sign::CloseParen) {
                self.expect(Sign::Comma)?;
            }
        }
        self.advance()?;
        Ok(values.into())
    }

    fn new_object(&mut self) -> Result<Id> {
        let place = self.token.start;
        self.advance()?;
        if self.eat(Sign::Dot)? {
            if !self.eat_name(names::TARGET)? || !self.may_use_new_target() {
                return self.unexpected();
            }
            return Ok(self.node(Node::NewTarget, place));
        }
        let is_import = self.token.kind == Kind::Word(Word::Import)
            && self.peek()?.kind != Kind::Sign(Sign::OpenParen);
        let mut class = match self.token.kind {
            Kind::Word(Word::New) => self.deeper(Self::new_object)?,
            Kind::Word(Word::Super) => self.parent_use()?,
            Kind::Word(Word::Import) if is_import => self.import_use()?,
            Kind::Word(Word::Import) => return self.problem("Cannot use new with import"),
            _ => self.primary()?,
        };
        loop {
            class = match self.token.kind {
                Kind::Sign(Sign::Dot) => {
                    self.advance()?;
                    self.member(class)?
                }
                Kind::Sign(Sign::OpenBracket) => self.item(class)?,
                Kind::Template { .. } => self.template(Some(class))?,
                Kind::Sign(Sign::Maybe) => return self.unexpected(),
                _ => break,
            };
        }
        let values = if self.is(Sign::OpenParen) {
            self.arguments()?
        } else {
            Box::default()
        };
        Ok(self.node(Node::New(class, values), place))
    }

    fn may_use_new_target(&self) -> bool {
        let contexts = self.outer.iter().chain([&self.context]).rev();
        contexts
            .map(|context| context.kind)
            .find(|kind| *kind != FunctionKind::Arrow)
            .is_some_and(|kind| !matches!(kind, FunctionKind::Script | FunctionKind::Module))
    }

    fn parent_use(&mut self) -> Result<Id> {
        let place = self.token.start;
        self.advance()?;
        let contexts = self.outer.iter().chain([&self.context]).rev();
        let kind = contexts
            .map(|context| context.kind)
            .find(|kind| *kind != FunctionKind::Arrow);
        if self.is(Sign::OpenParen) && kind == Some(FunctionKind::ChildConstructor) {
            let values = self.arguments()?;
            return Ok(self.node(Node::SuperCall(values), place));
        }
        let is_method = matches!(
            kind,
            Some(
                FunctionKind::Method
                    | FunctionKind::Constructor
                    | FunctionKind::ChildConstructor
                    | FunctionKind::Fields
            )
        );
        if is_method && self.eat(Sign::Dot)? {
            let name = self.property_name()?;
            return Ok(self.node(Node::SuperMember(name), place));
        }
        if is_method && self.eat(Sign::OpenBracket)? {
            let key = self.expression_with_in()?;
            self.expect(Sign::CloseBracket)?;
            return Ok(self.node(Node::SuperItem(key), place));
        }
        self.problem_at("'super' keyword unexpected here", place)
    }

    fn import_use(&mut self) -> Result<Id> {
        let place = self.token.start;
        self.advance()?;
        if self.eat(Sign::Dot)? {
            if !self.eat_name(names::META)? || !self.is_in_module() {
                return self.problem("Cannot use 'import.meta' outside a module");
            }
            return Ok(self.node(Node::ModuleAbout, place));
        }
        self.expect(Sign::OpenParen)?;
        let value = self.with_in(Self::value)?;
        if self.eat(Sign::Comma)? && !self.is(Sign::CloseParen) {
            self.with_in(Self::value)?;
            self.eat(Sign::Comma)?;
        }
        self.expect(Sign::CloseParen)?;
        Ok(self.node(Node::Import(value), place))
    }

    fn primary(&mut self) -> Result<Id> {
        let token = self.token;
        let place = token.start;
        let node = match token.kind {
            Kind::Name(name) => {
                if name == names::ASYNC
                    && !token.has_escape
                    && let Some(function) = self.async_function()?
                {
                    return Ok(function);
                }
                if self.is_reserved(name) {
                    return self.problem("Unexpected reserved word");
                }
                if name == names::AWAIT {
                    self.seen.awaited_name = Some(place);
                }
                if name == names::ARGUMENTS && self.is_in_fields() {
                    return self.problem("'arguments' is not allowed in class field initializer");
                }
                Node::Name(name)
            }
            Kind::Number(value) => {
                self.refuse_octal()?;
                Node::Number(value)
            }
            Kind::Text(text) => {
                self.refuse_octal()?;
                Node::Text(text)
            }
            Kind::Big(digits) => Node::Big(digits),
            Kind::Template { .. } => return self.template(None),
            Kind::Word(_) if token.has_escape => {
                return self.problem("Keyword must not contain escaped characters");
            }
            Kind::Word(Word::This) => Node::This,
            Kind::Word(Word::Null) => Node::Null,
            Kind::Word(Word::True) => Node::Bool(true),
            Kind::Word(Word::False) => Node::Bool(false),
            Kind::Word(Word::Function) => return self.function_expression(false),
            Kind::Word(Word::Class) => return self.class_expression(),
            Kind::Sign(Sign::OpenParen) => return self.parens(),
            Kind::Sign(Sign::OpenBracket) => return self.array(),
            Kind::Sign(Sign::OpenBrace) => return self.object(),
            Kind::Sign(Sign::Divide | Sign::DivideIs) => {
                let (body, flags) = self.lexer.pattern(self.atoms, token.start)?;
                crate::pattern::check(&self.atoms.letters(body), &self.atoms.letters(flags))
                    .map_err(|reason| crate::lexer::Problem { reason, place })?;
                Node::Pattern(body, flags)
            }
            _ => return self.unexpected(),
        };
        self.advance()?;
        Ok(self.node(node, place))
    }

    fn is_in_fields(&self) -> bool {
        let mut contexts = self.outer.iter().chain([&self.context]).rev();
        let found = contexts.find(|context| context.kind != FunctionKind::Arrow);
        found.is_some_and(|context| context.kind == FunctionKind::Fields)
    }

    pub(super) const fn refuse_octal(&self) -> Result<()> {
        if self.token.is_old_octal && self.context.is_strict {
            return self.problem(super::functions::OCTAL);
        }
        Ok(())
    }

    fn template(&mut self, tag: Option<Id>) -> Result<Id> {
        let place = self.token.start;
        let (mut cooked, mut raw, mut parts) = (Vec::new(), Vec::new(), Vec::new());
        loop {
            let (part, is_last) = self.lexer.template_part(self.atoms)?;
            if part.cooked.is_none() && tag.is_none() {
                return self.problem("Invalid escape sequence in template");
            }
            cooked.push(part.cooked);
            raw.push(part.raw);
            self.advance()?;
            if is_last {
                break;
            }
            parts.push(self.expression_with_in()?);
            if !self.is(Sign::CloseBrace) {
                return self.unexpected();
            }
        }
        let template = Template {
            tag,
            cooked: cooked.into(),
            raw: raw.into(),
            parts: parts.into(),
        };
        Ok(self.node(Node::Template(Box::new(template)), place))
    }

    fn array(&mut self) -> Result<Id> {
        let place = self.token.start;
        self.advance()?;
        let mut items = Vec::new();
        while !self.is(Sign::CloseBracket) {
            let at = self.token.start;
            if self.eat(Sign::Comma)? {
                items.push(self.node(Node::Gap, at));
                continue;
            }
            let item = if self.eat(Sign::Spread)? {
                let value = self.with_in(Self::assignment)?;
                self.node(Node::Spread(value), at)
            } else {
                self.with_in(Self::assignment)?
            };
            items.push(item);
            if !self.is(Sign::CloseBracket) {
                self.expect(Sign::Comma)?;
                if matches!(self.tree.node(item), Node::Spread(_)) {
                    self.closed.push(place);
                }
            }
        }
        self.advance()?;
        Ok(self.node(Node::Array(items.into()), place))
    }

    fn object(&mut self) -> Result<Id> {
        let place = self.token.start;
        self.advance()?;
        let mut properties = Vec::new();
        let mut has_prototype = false;
        while !self.is(Sign::CloseBrace) {
            let at = self.token.start;
            let property = self.with_in(Self::property)?;
            if matches!(property, Property::Prototype(_)) {
                if has_prototype {
                    self.cover.get_or_insert(at);
                }
                has_prototype = true;
            }
            let is_rest = matches!(property, Property::Spread(_));
            properties.push(property);
            if !self.is(Sign::CloseBrace) {
                self.expect(Sign::Comma)?;
                if is_rest {
                    self.closed.push(place);
                }
            }
        }
        self.advance()?;
        Ok(self.node(Node::Object(properties.into()), place))
    }

    pub(super) fn key(&mut self) -> Result<Id> {
        let token = self.token;
        let node = match token.kind {
            Kind::Sign(Sign::OpenBracket) => {
                self.advance()?;
                let key = self.with_in(Self::value)?;
                self.expect(Sign::CloseBracket)?;
                return Ok(self.node(Node::Parens(key), token.start));
            }
            Kind::Number(value) => {
                let text = crate::numbers::letters_of(value);
                Node::Text(self.atoms.intern_letters(&text))
            }
            Kind::Big(digits) => {
                let text = self.atoms.letters(digits);
                let text = text.part(0..text.len() - 1);
                Node::Text(self.atoms.intern_letters(&text))
            }
            Kind::Text(text) => Node::Text(text),
            _ => {
                let name = self.property_name()?;
                return Ok(self.node(Node::Text(name), token.start));
            }
        };
        self.advance()?;
        Ok(self.node(node, token.start))
    }

    pub(super) const fn ends_key(&self) -> bool {
        matches!(
            self.token.kind,
            Kind::End
                | Kind::Sign(
                    Sign::Comma
                        | Sign::CloseBrace
                        | Sign::Colon
                        | Sign::OpenParen
                        | Sign::Is
                        | Sign::Semicolon
                )
        )
    }

    fn property(&mut self) -> Result<Property> {
        let token = self.token;
        if self.eat(Sign::Spread)? {
            return Ok(Property::Spread(self.assignment()?));
        }
        let (mut is_async, mut is_generator, mut access) = (false, false, Access::Plain);
        let mut key = None;
        if let Kind::Name(name @ (names::ASYNC | names::GET | names::SET)) = token.kind {
            self.advance()?;
            if self.ends_key() || token.has_escape {
                key = Some(self.node(Node::Text(name), token.start));
            } else {
                match name {
                    names::ASYNC if self.token.is_on_new_line => return self.unexpected(),
                    names::ASYNC => is_async = true,
                    names::GET => access = Access::Getter,
                    _ => access = Access::Setter,
                }
            }
        }
        if key.is_none() && access == Access::Plain && self.eat(Sign::Times)? {
            is_generator = true;
        }
        let key_token = if key.is_some() { token } else { self.token };
        let key = match key {
            Some(key) => key,
            None => self.key()?,
        };
        if is_async || is_generator || access != Access::Plain || self.is(Sign::OpenParen) {
            let function = self.method(
                FunctionKind::Method,
                (is_async, is_generator),
                access,
                token.start,
            )?;
            return Ok(Property::Method {
                key,
                function,
                access,
            });
        }
        if self.eat(Sign::Colon)? {
            let value = self.assignment()?;
            let is_computed = matches!(self.tree.node(key), Node::Parens(_));
            if !is_computed && matches!(self.tree.node(key), Node::Text(names::OWN_PROTO)) {
                return Ok(Property::Prototype(value));
            }
            return Ok(Property::Value { key, value });
        }
        let Kind::Name(name) = key_token.kind else {
            return self.unexpected();
        };
        if self.is_reserved(name) {
            return self.problem_at("Unexpected reserved word", key_token.start);
        }
        let place = self.node(Node::Name(name), key_token.start);
        let at = self.token.start;
        let other = if self.eat(Sign::Is)? {
            let other = self.value()?;
            self.cover = Some(at);
            Some(other)
        } else {
            None
        };
        Ok(Property::Short { name, other, place })
    }
}
