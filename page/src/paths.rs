use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

use choscormobile_math::floor;
use choscormobile_script::numbers;

use crate::dom::{AttributeSpace, Content, Document, NodeId, Space};

const DEEPEST: u16 = 100;
const MOST_PAIRS: u16 = 400;
const LONGEST_TEXT: usize = 1 << 22;
const LETTERS_PER_STEP: usize = 16;

pub type Spaces = BTreeMap<String, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    pub node: NodeId,
    pub attribute: Option<usize>,
}

#[derive(Clone, Debug)]
pub enum Value {
    Nodes(Vec<Found>),
    Number(f64),
    Text(String),
    Truth(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Written,
    Kind,
    Space,
    TooLong,
}

type Result<T> = core::result::Result<T, Fault>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Ancestor,
    AncestorOrSelf,
    Attribute,
    Child,
    Descendant,
    DescendantOrSelf,
    Following,
    FollowingSibling,
    Namespace,
    Parent,
    Preceding,
    PrecedingSibling,
    Itself,
}

const AXES: [(&str, Axis); 13] = [
    ("ancestor", Axis::Ancestor),
    ("ancestor-or-self", Axis::AncestorOrSelf),
    ("attribute", Axis::Attribute),
    ("child", Axis::Child),
    ("descendant", Axis::Descendant),
    ("descendant-or-self", Axis::DescendantOrSelf),
    ("following", Axis::Following),
    ("following-sibling", Axis::FollowingSibling),
    ("namespace", Axis::Namespace),
    ("parent", Axis::Parent),
    ("preceding", Axis::Preceding),
    ("preceding-sibling", Axis::PrecedingSibling),
    ("self", Axis::Itself),
];

const FUNCTIONS: [(&str, usize, usize); 27] = [
    ("last", 0, 0),
    ("position", 0, 0),
    ("count", 1, 1),
    ("id", 1, 1),
    ("local-name", 0, 1),
    ("namespace-uri", 0, 1),
    ("name", 0, 1),
    ("string", 0, 1),
    ("concat", 2, usize::MAX),
    ("starts-with", 2, 2),
    ("contains", 2, 2),
    ("substring-before", 2, 2),
    ("substring-after", 2, 2),
    ("substring", 2, 3),
    ("string-length", 0, 1),
    ("normalize-space", 0, 1),
    ("translate", 3, 3),
    ("boolean", 1, 1),
    ("not", 1, 1),
    ("true", 0, 0),
    ("false", 0, 0),
    ("lang", 1, 1),
    ("number", 0, 1),
    ("sum", 1, 1),
    ("floor", 1, 1),
    ("ceiling", 1, 1),
    ("round", 1, 1),
];

#[derive(Clone, Debug)]
pub enum Test {
    Any,
    Text,
    Comment,
    Instruction(Option<String>),
    Name(Option<String>, Option<String>),
}

#[derive(Clone, Debug)]
pub struct Step {
    axis: Axis,
    test: Test,
    filters: Vec<Expression>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pair {
    Or,
    And,
    Equal,
    Unequal,
    Less,
    LessOrEqual,
    More,
    MoreOrEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Union,
}

#[derive(Clone, Debug)]
pub enum Start {
    Here,
    Root,
    Value(Box<Expression>, Vec<Expression>),
}

#[derive(Clone, Debug)]
pub enum Expression {
    Pair(Pair, Box<Self>, Box<Self>),
    Negative(Box<Self>),
    Text(String),
    Number(f64),
    Call(&'static str, Vec<Self>),
    Path(Start, Vec<Step>),
}

#[derive(Clone, Debug, PartialEq)]
enum Word<'a> {
    Name(&'a str),
    Number(f64),
    Text(&'a str),
    Mark(&'a str),
    End,
}

struct Reader<'a> {
    rest: &'a str,
    word: Word<'a>,
    depth: u16,
    pairs: u16,
    prefixes: Vec<String>,
}

const fn is_space(letter: char) -> bool {
    matches!(letter, ' ' | '\t' | '\n' | '\r')
}

fn starts_name(letter: char) -> bool {
    letter == '_' || letter.is_alphabetic()
}

fn goes_on(letter: char) -> bool {
    matches!(letter, '-' | '.' | '\u{B7}' | '\u{300}'..='\u{36F}')
        || starts_name(letter)
        || letter.is_numeric()
}

impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at_checked(size).unwrap_or((self.rest, ""));
        self.rest = rest;
        taken
    }

    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches(is_space);
    }

    fn step(&mut self) -> Result<Word<'a>> {
        self.skip_space();
        let first = self.rest.chars().next();
        let next = self.rest.chars().nth(1);
        let word = match first {
            None => Word::End,
            Some(quote @ ('"' | '\'')) => {
                self.take(1);
                let size = self.rest.find(quote).ok_or(Fault::Written)?;
                let text = self.take(size);
                self.take(1);
                Word::Text(text)
            }
            Some(letter)
                if letter.is_ascii_digit()
                    || letter == '.' && next.is_some_and(|next| next.is_ascii_digit()) =>
            {
                let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
                let mut size = digits(self.rest);
                if let Some(after) = self
                    .rest
                    .get(size..)
                    .and_then(|rest| rest.strip_prefix('.'))
                {
                    size += 1 + digits(after);
                }
                Word::Number(number_in(self.take(size)))
            }
            Some(letter) if starts_name(letter) => {
                let size = self.rest.find(|letter| !goes_on(letter));
                Word::Name(self.take(size.unwrap_or(self.rest.len())))
            }
            Some(_) => {
                let marks = [
                    "//", "::", "..", "!=", "<=", ">=", "/", "(", ")", "[", "]", ".", "@", ",",
                    "|", "+", "-", "=", "<", ">", "*", "$", ":",
                ];
                let mark = marks.iter().find(|mark| self.rest.starts_with(**mark));
                Word::Mark(self.take(mark.ok_or(Fault::Written)?.len()))
            }
        };
        Ok(core::mem::replace(&mut self.word, word))
    }

    fn is(&self, mark: &str) -> bool {
        matches!(&self.word, Word::Mark(own) if *own == mark)
    }

    fn eat(&mut self, mark: &str) -> Result<bool> {
        let has_it = self.is(mark);
        if has_it {
            self.step()?;
        }
        Ok(has_it)
    }

    fn need(&mut self, mark: &str) -> Result<()> {
        if self.eat(mark)? {
            Ok(())
        } else {
            Err(Fault::Written)
        }
    }

    fn pair(&self) -> Option<(Pair, u8)> {
        Some(match &self.word {
            Word::Name("or") => (Pair::Or, 1),
            Word::Name("and") => (Pair::And, 2),
            Word::Mark("=") => (Pair::Equal, 3),
            Word::Mark("!=") => (Pair::Unequal, 3),
            Word::Mark("<") => (Pair::Less, 4),
            Word::Mark("<=") => (Pair::LessOrEqual, 4),
            Word::Mark(">") => (Pair::More, 4),
            Word::Mark(">=") => (Pair::MoreOrEqual, 4),
            Word::Mark("+") => (Pair::Add, 5),
            Word::Mark("-") => (Pair::Subtract, 5),
            Word::Mark("*") => (Pair::Multiply, 6),
            Word::Name("div") => (Pair::Divide, 6),
            Word::Name("mod") => (Pair::Remainder, 6),
            Word::Mark("|") => (Pair::Union, 8),
            _ => return None,
        })
    }

    fn expression(&mut self, least: u8) -> Result<Expression> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(Fault::Written);
        }
        let mut left = if least <= 7 && self.eat("-")? {
            Expression::Negative(Box::new(self.expression(7)?))
        } else {
            self.path()?
        };
        while let Some((pair, strength)) = self.pair().filter(|(_, strength)| *strength >= least) {
            self.pairs += 1;
            if self.pairs > MOST_PAIRS {
                return Err(Fault::Written);
            }
            self.step()?;
            let right = self.expression(strength + 1)?;
            left = Expression::Pair(pair, Box::new(left), Box::new(right));
        }
        self.depth -= 1;
        Ok(left)
    }

    fn starts_step(&self) -> bool {
        match &self.word {
            Word::Name(_) => true,
            Word::Mark(mark) => matches!(*mark, "." | ".." | "@" | "*"),
            _ => false,
        }
    }

    fn calls(&self) -> bool {
        let rest = self.rest.trim_start_matches(is_space);
        match &self.word {
            Word::Name(name) => {
                rest.starts_with('(')
                    && !["comment", "text", "processing-instruction", "node"].contains(name)
            }
            Word::Mark(mark) => matches!(*mark, "(" | "$"),
            Word::Text(_) | Word::Number(_) => true,
            Word::End => false,
        }
    }

    fn path(&mut self) -> Result<Expression> {
        let mut steps = Vec::new();
        let start = if self.calls() {
            let value = self.primary()?;
            let filters = self.filters()?;
            if filters.is_empty() && !self.is("/") && !self.is("//") {
                return Ok(value);
            }
            Start::Value(Box::new(value), filters)
        } else if self.is("/") {
            self.step()?;
            if self.starts_step() {
                self.one_step(&mut steps)?;
            }
            Start::Root
        } else if self.is("//") {
            Start::Root
        } else {
            self.one_step(&mut steps)?;
            Start::Here
        };
        loop {
            if self.eat("//")? {
                steps.push(Step {
                    axis: Axis::DescendantOrSelf,
                    test: Test::Any,
                    filters: Vec::new(),
                });
            } else if !self.eat("/")? {
                break;
            }
            self.one_step(&mut steps)?;
        }
        Ok(Expression::Path(start, steps))
    }

    fn primary(&mut self) -> Result<Expression> {
        Ok(match self.step()? {
            Word::Text(text) => Expression::Text(text.into()),
            Word::Number(number) => Expression::Number(number),
            Word::Mark("(") => {
                let inner = self.expression(1)?;
                self.need(")")?;
                inner
            }
            Word::Name(name) => {
                self.need("(")?;
                let mut all = Vec::new();
                if !self.is(")") {
                    all.push(self.expression(1)?);
                    while self.eat(",")? {
                        all.push(self.expression(1)?);
                    }
                }
                self.need(")")?;
                let known = FUNCTIONS.iter().find(|(known, ..)| *known == name);
                let (name, least, most) = known.ok_or(Fault::Written)?;
                if !(*least..=*most).contains(&all.len()) {
                    return Err(Fault::Written);
                }
                Expression::Call(name, all)
            }
            _ => return Err(Fault::Written),
        })
    }

    fn filters(&mut self) -> Result<Vec<Expression>> {
        let mut filters = Vec::new();
        while self.eat("[")? {
            filters.push(self.expression(1)?);
            self.need("]")?;
        }
        Ok(filters)
    }

    fn one_step(&mut self, steps: &mut Vec<Step>) -> Result<()> {
        for (mark, axis) in [(".", Axis::Itself), ("..", Axis::Parent)] {
            if self.eat(mark)? {
                let (test, filters) = (Test::Any, Vec::new());
                steps.push(Step {
                    axis,
                    test,
                    filters,
                });
                return Ok(());
            }
        }
        let mut axis = Axis::Child;
        if self.eat("@")? {
            axis = Axis::Attribute;
        } else if let Word::Name(name) = self.word
            && self.rest.trim_start_matches(is_space).starts_with("::")
        {
            let known = AXES.iter().find(|(known, _)| *known == name);
            axis = known.ok_or(Fault::Written)?.1;
            self.step()?;
            self.step()?;
        }
        let test = self.test()?;
        let filters = self.filters()?;
        steps.push(Step {
            axis,
            test,
            filters,
        });
        Ok(())
    }

    fn test(&mut self) -> Result<Test> {
        let name = match self.step()? {
            Word::Mark("*") => return Ok(Test::Name(None, None)),
            Word::Name(name) => name,
            _ => return Err(Fault::Written),
        };
        if self.is("(") {
            self.step()?;
            let test = match name {
                "node" => Test::Any,
                "text" => Test::Text,
                "comment" => Test::Comment,
                "processing-instruction" => match self.word {
                    Word::Text(text) => {
                        self.step()?;
                        Test::Instruction(Some(text.into()))
                    }
                    _ => Test::Instruction(None),
                },
                _ => return Err(Fault::Written),
            };
            self.need(")")?;
            return Ok(test);
        }
        if !self.is(":") {
            return Ok(Test::Name(None, Some(name.into())));
        }
        self.step()?;
        let local = match self.step()? {
            Word::Mark("*") => None,
            Word::Name(local) => Some(local.into()),
            _ => return Err(Fault::Written),
        };
        self.prefixes.push(name.into());
        Ok(Test::Name(Some(name.into()), local))
    }
}

pub fn read(text: &str) -> Result<(Expression, Vec<String>)> {
    let mut reader = Reader {
        rest: text,
        word: Word::End,
        depth: 0,
        pairs: 0,
        prefixes: Vec::new(),
    };
    reader.step()?;
    let expression = reader.expression(1)?;
    if reader.word != Word::End {
        return Err(Fault::Written);
    }
    reader.prefixes.sort();
    reader.prefixes.dedup();
    Ok((expression, reader.prefixes))
}

fn number_in(text: &str) -> f64 {
    let text = text.trim_matches(is_space);
    let plain = text.strip_prefix('-').unwrap_or(text);
    let is_number = plain.bytes().any(|byte| byte.is_ascii_digit())
        && plain
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.');
    if is_number {
        text.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

fn number_text(number: f64) -> String {
    if number.is_nan() {
        "NaN".into()
    } else if number.is_infinite() {
        (if number > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        })
        .into()
    } else if number == 0.0 {
        "0".into()
    } else {
        format!("{number}")
    }
}

const fn address(space: Space) -> &'static str {
    match space {
        Space::Html => "http://www.w3.org/1999/xhtml",
        Space::Svg => "http://www.w3.org/2000/svg",
        Space::MathMl => "http://www.w3.org/1998/Math/MathML",
    }
}

const fn attribute_address(space: AttributeSpace) -> &'static str {
    match space {
        AttributeSpace::None => "",
        AttributeSpace::XLink => "http://www.w3.org/1999/xlink",
        AttributeSpace::Xml => "http://www.w3.org/XML/1998/namespace",
        AttributeSpace::XmlNs => "http://www.w3.org/2000/xmlns/",
    }
}

#[derive(Clone, Copy)]
struct Place {
    here: Found,
    position: usize,
    size: usize,
}

pub struct Search<'a> {
    document: &'a Document,
    spaces: &'a Spaces,
    ranks: Vec<u32>,
    left: u64,
}

impl<'a> Search<'a> {
    pub const fn new(document: &'a Document, spaces: &'a Spaces, left: u64) -> Self {
        Self {
            document,
            spaces,
            ranks: Vec::new(),
            left,
        }
    }

    pub const fn left(&self) -> u64 {
        self.left
    }

    pub fn run(&mut self, expression: &Expression, here: Found) -> Result<Value> {
        let place = Place {
            here,
            position: 1,
            size: 1,
        };
        self.value(expression, place)
    }

    fn spend(&mut self, steps: usize) -> Result<()> {
        let steps = u64::try_from(steps).unwrap_or(u64::MAX);
        self.left = self.left.checked_sub(steps).ok_or(Fault::TooLong)?;
        Ok(())
    }

    fn sort(&mut self, found: &mut Vec<Found>) -> Result<()> {
        let Some(first) = found.first() else {
            return Ok(());
        };
        if found.len() == 1 {
            return Ok(());
        }
        if self.ranks.is_empty() {
            let root = self.document.root_of(first.node);
            self.spend(self.document.len() / 8)?;
            self.ranks = alloc::vec![0; self.document.len()];
            for (rank, id) in self.document.descendants(root).enumerate() {
                self.ranks[id.index()] = u32::try_from(rank + 1).unwrap_or(u32::MAX);
            }
        }
        self.spend(found.len())?;
        found.sort_by_key(|found| (self.ranks[found.node.index()], found.attribute));
        found.dedup();
        Ok(())
    }

    fn text_of(&mut self, found: Found) -> Result<String> {
        let document = self.document;
        if let Some(attribute) = found.attribute {
            let element = document.element(found.node);
            let attribute = element.and_then(|element| element.attributes.get(attribute));
            return Ok(attribute.map_or_else(String::new, |held| String::from(&*held.value)));
        }
        let text = match &document.node(found.node).content {
            Content::Text(text)
            | Content::Comment(text)
            | Content::Instruction { data: text, .. } => text.clone(),
            _ => {
                let inner = document.descendants(found.node);
                let mut steps = 0;
                let texts = inner.filter_map(|id| {
                    steps += 1;
                    match &document.node(id).content {
                        Content::Text(text) => Some(text.as_str()),
                        _ => None,
                    }
                });
                let text = texts.collect::<String>();
                self.spend(steps)?;
                text
            }
        };
        self.spend(text.len() / LETTERS_PER_STEP)?;
        Ok(text)
    }

    fn text(&mut self, value: Value) -> Result<String> {
        match value {
            Value::Nodes(found) => match found.first() {
                Some(first) => self.text_of(*first),
                None => Ok(String::new()),
            },
            Value::Number(number) => Ok(number_text(number)),
            Value::Text(text) => Ok(text),
            Value::Truth(is_true) => Ok((if is_true { "true" } else { "false" }).into()),
        }
    }

    pub fn as_text(&mut self, value: &Value) -> Result<String> {
        self.text(value.clone())
    }

    pub fn as_number(&mut self, value: &Value) -> Result<f64> {
        self.number(value.clone())
    }

    fn number(&mut self, value: Value) -> Result<f64> {
        Ok(match value {
            Value::Number(number) => number,
            Value::Truth(is_true) => f64::from(u8::from(is_true)),
            value => number_in(&self.text(value)?),
        })
    }

    fn value(&mut self, expression: &Expression, place: Place) -> Result<Value> {
        self.spend(1)?;
        Ok(match expression {
            Expression::Pair(pair, left, right) => return self.pair(*pair, (left, right), place),
            Expression::Negative(inner) => {
                let inner = self.value(inner, place)?;
                Value::Number(-self.number(inner)?)
            }
            Expression::Text(text) => Value::Text(text.clone()),
            Expression::Number(number) => Value::Number(*number),
            Expression::Call(name, given) => return self.call(name, given, place),
            Expression::Path(start, steps) => {
                let mut found = match start {
                    Start::Here => Vec::from([place.here]),
                    Start::Root => Vec::from([Found {
                        node: self.document.root_of(place.here.node),
                        attribute: None,
                    }]),
                    Start::Value(value, filters) => {
                        let Value::Nodes(mut found) = self.value(value, place)? else {
                            return Err(Fault::Kind);
                        };
                        for filter in filters {
                            found = self.filtered(found, filter)?;
                        }
                        found
                    }
                };
                for step in steps {
                    let mut all = Vec::new();
                    for from in found {
                        let mut near = self.near(from, step)?;
                        for filter in &step.filters {
                            near = self.filtered(near, filter)?;
                        }
                        all.append(&mut near);
                    }
                    self.sort(&mut all)?;
                    found = all;
                }
                Value::Nodes(found)
            }
        })
    }

    fn filtered(&mut self, found: Vec<Found>, filter: &Expression) -> Result<Vec<Found>> {
        let size = found.len();
        let mut kept = Vec::new();
        for (number, here) in found.into_iter().enumerate() {
            let position = number + 1;
            let place = Place {
                here,
                position,
                size,
            };
            let is_kept = match self.value(filter, place)? {
                Value::Number(wanted) => {
                    wanted.total_cmp(&numbers::from_usize(position)) == Ordering::Equal
                }
                value => value.is_true(),
            };
            if is_kept {
                kept.push(here);
            }
        }
        Ok(kept)
    }

    fn near(&mut self, from: Found, step: &Step) -> Result<Vec<Found>> {
        let document = self.document;
        let Found { node, attribute } = from;
        let plain = |node| Found {
            node,
            attribute: None,
        };
        if step.axis == Axis::Attribute {
            let count = match document.element(node) {
                Some(element) if attribute.is_none() => element.attributes.len(),
                _ => 0,
            };
            let all = (0..count).map(|place| Found {
                node,
                attribute: Some(place),
            });
            return self.chosen(all, step);
        }
        if attribute.is_some() {
            let up = document.up(node).map(plain);
            let itself = core::iter::once(from);
            return match step.axis {
                Axis::Ancestor => self.chosen(up, step),
                Axis::AncestorOrSelf => self.chosen(itself.chain(up), step),
                Axis::Parent => self.chosen(up.take(1), step),
                Axis::DescendantOrSelf | Axis::Itself => self.chosen(itself, step),
                Axis::Following => {
                    let inner = document.descendants(node).map(plain);
                    let after = after(document, node).map(plain);
                    self.chosen(inner.chain(after), step)
                }
                Axis::Preceding => self.chosen(before(document, node).map(plain), step),
                _ => Ok(Vec::new()),
            };
        }
        let itself = core::iter::once(node);
        let inner = document.descendants(node);
        let up = document.up(node);
        let next = |id: &NodeId| document.node(*id).next;
        let previous = |id: &NodeId| document.node(*id).previous;
        match step.axis {
            Axis::Ancestor => self.chosen(up.skip(1).map(plain), step),
            Axis::AncestorOrSelf => self.chosen(up.map(plain), step),
            Axis::Child => self.chosen(document.children(node).map(plain), step),
            Axis::Descendant => self.chosen(inner.map(plain), step),
            Axis::DescendantOrSelf => self.chosen(itself.chain(inner).map(plain), step),
            Axis::Following => self.chosen(after(document, node).map(plain), step),
            Axis::FollowingSibling => {
                let all = core::iter::successors(next(&node), next);
                self.chosen(all.map(plain), step)
            }
            Axis::Parent => self.chosen(up.skip(1).take(1).map(plain), step),
            Axis::Preceding => self.chosen(before(document, node).map(plain), step),
            Axis::PrecedingSibling => {
                let all = core::iter::successors(previous(&node), previous);
                self.chosen(all.map(plain), step)
            }
            Axis::Itself => self.chosen(itself.map(plain), step),
            Axis::Attribute | Axis::Namespace => Ok(Vec::new()),
        }
    }

    fn chosen(&mut self, all: impl Iterator<Item = Found>, step: &Step) -> Result<Vec<Found>> {
        let space = match &step.test {
            Test::Name(Some(prefix), _) => Some(self.spaces.get(prefix).ok_or(Fault::Space)?),
            _ => None,
        };
        let space = space.map(String::as_str);
        let mut chosen = Vec::new();
        for found in all {
            self.spend(1)?;
            if fits(self.document, found, &step.test, space) {
                chosen.push(found);
            }
        }
        Ok(chosen)
    }

    fn pair(
        &mut self,
        pair: Pair,
        (left, right): (&Expression, &Expression),
        place: Place,
    ) -> Result<Value> {
        let one = self.value(left, place)?;
        if matches!(pair, Pair::Or | Pair::And) && one.is_true() == (pair == Pair::Or) {
            return Ok(Value::Truth(pair == Pair::Or));
        }
        let two = self.value(right, place)?;
        Ok(match pair {
            Pair::Or | Pair::And => Value::Truth(two.is_true()),
            Pair::Union => {
                let (Value::Nodes(mut one), Value::Nodes(two)) = (one, two) else {
                    return Err(Fault::Kind);
                };
                one.extend(two);
                self.sort(&mut one)?;
                Value::Nodes(one)
            }
            Pair::Add | Pair::Subtract | Pair::Multiply | Pair::Divide | Pair::Remainder => {
                let (one, two) = (self.number(one)?, self.number(two)?);
                Value::Number(match pair {
                    Pair::Add => one + two,
                    Pair::Subtract => one - two,
                    Pair::Multiply => one * two,
                    Pair::Divide => one / two,
                    _ => one % two,
                })
            }
            _ => Value::Truth(self.compare(pair, one, two)?),
        })
    }

    fn compare(&mut self, pair: Pair, one: Value, two: Value) -> Result<bool> {
        match (one, two) {
            (Value::Nodes(one), Value::Nodes(two)) => {
                let mut texts = Vec::new();
                for found in two {
                    texts.push(Value::Text(self.text_of(found)?));
                }
                for found in one {
                    let text = Value::Text(self.text_of(found)?);
                    self.spend(texts.len())?;
                    if texts.iter().any(|other| compared(pair, &text, other)) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (Value::Nodes(nodes), Value::Truth(other)) => Ok(compared(
                pair,
                &Value::Truth(!nodes.is_empty()),
                &Value::Truth(other),
            )),
            (Value::Truth(other), Value::Nodes(nodes)) => Ok(compared(
                pair,
                &Value::Truth(other),
                &Value::Truth(!nodes.is_empty()),
            )),
            (Value::Nodes(nodes), other) => {
                for found in nodes {
                    let text = Value::Text(self.text_of(found)?);
                    if compared(pair, &text, &other) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (other, Value::Nodes(nodes)) => {
                for found in nodes {
                    let text = Value::Text(self.text_of(found)?);
                    if compared(pair, &other, &text) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            (one, two) => Ok(compared(pair, &one, &two)),
        }
    }

    fn call(&mut self, name: &str, given: &[Expression], place: Place) -> Result<Value> {
        let mut all = Vec::new();
        let mut size = 0;
        for one in given {
            let value = self.value(one, place)?;
            let value = if name == "concat" {
                let text = self.text(value)?;
                size += text.len();
                if size > LONGEST_TEXT {
                    return Err(Fault::TooLong);
                }
                Value::Text(text)
            } else {
                value
            };
            all.push(value);
        }
        let mut all = all.into_iter();
        let here = || Value::Nodes(Vec::from([place.here]));
        Ok(match name {
            "last" => Value::Number(numbers::from_usize(place.size)),
            "position" => Value::Number(numbers::from_usize(place.position)),
            "count" | "sum" => {
                let Some(Value::Nodes(found)) = all.next() else {
                    return Err(Fault::Kind);
                };
                if name == "count" {
                    return Ok(Value::Number(numbers::from_usize(found.len())));
                }
                let mut sum = 0.0;
                for found in found {
                    sum += number_in(&self.text_of(found)?);
                }
                Value::Number(sum)
            }
            "id" => self.by_id(all.next(), place)?,
            "local-name" | "namespace-uri" | "name" => {
                let Value::Nodes(found) = all.next().unwrap_or_else(here) else {
                    return Err(Fault::Kind);
                };
                let found = found.first();
                let name = found.map_or("", |found| name_part(self.document, *found, name));
                Value::Text(name.into())
            }
            "true" | "false" => Value::Truth(name == "true"),
            "boolean" | "not" => {
                let is_true = all.next().is_some_and(|value| value.is_true());
                Value::Truth(is_true == (name == "boolean"))
            }
            "number" | "floor" | "ceiling" | "round" => {
                let number = self.number(all.next().unwrap_or_else(here))?;
                Value::Number(match name {
                    "floor" => floor(number),
                    "ceiling" => -floor(-number),
                    "round" if number.is_finite() => floor(number + 0.5),
                    _ => number,
                })
            }
            "lang" => {
                let wanted = self.text(all.next().unwrap_or_else(here))?;
                Value::Truth(self.speaks(place.here.node, &wanted.to_ascii_lowercase()))
            }
            _ => {
                let first = self.text(all.next().unwrap_or_else(here))?;
                self.spend(first.len() / LETTERS_PER_STEP)?;
                return self.letters(name, first, all);
            }
        })
    }

    fn letters(
        &mut self,
        name: &str,
        first: String,
        mut rest: impl Iterator<Item = Value>,
    ) -> Result<Value> {
        if name == "concat" {
            let mut text = first;
            for value in rest {
                text.push_str(&self.text(value)?);
            }
            return Ok(Value::Text(text));
        }
        if name == "substring" {
            let from = rest.next().map_or(Ok(1.0), |value| self.number(value))?;
            let from = floor(from + 0.5);
            let end = match rest.next() {
                Some(size) => from + floor(self.number(size)? + 0.5),
                None => f64::INFINITY,
            };
            let letters = first.chars().zip(1_u32..);
            let kept = letters.filter(|(_, place)| {
                let place = f64::from(*place);
                place >= from && place < end
            });
            return Ok(Value::Text(kept.map(|(letter, _)| letter).collect()));
        }
        let mut next = || {
            rest.next()
                .map_or(Ok(String::new()), |value| self.text(value))
        };
        Ok(match name {
            "starts-with" => Value::Truth(first.starts_with(&*next()?)),
            "contains" => Value::Truth(first.contains(&*next()?)),
            "substring-before" => {
                let found = first.split_once(&*next()?);
                Value::Text(found.map_or("", |(before, _)| before).into())
            }
            "substring-after" => {
                let found = first.split_once(&*next()?);
                Value::Text(found.map_or("", |(_, after)| after).into())
            }
            "string-length" => Value::Number(numbers::from_usize(first.chars().count())),
            "normalize-space" => {
                let words = first.split(is_space).filter(|word| !word.is_empty());
                Value::Text(words.collect::<Vec<_>>().join(" "))
            }
            "translate" => {
                let (old, new) = (next()?, next()?);
                let mut pairs = BTreeMap::new();
                let mut new = new.chars();
                for letter in old.chars() {
                    let to = new.next();
                    pairs.entry(letter).or_insert(to);
                }
                let letters = first.chars();
                let changed = letters.filter_map(|letter| match pairs.get(&letter) {
                    Some(to) => *to,
                    None => Some(letter),
                });
                Value::Text(changed.collect())
            }
            _ => Value::Text(first),
        })
    }

    fn by_id(&mut self, given: Option<Value>, place: Place) -> Result<Value> {
        let text = match given {
            Some(Value::Nodes(found)) => {
                let mut text = String::new();
                for found in found {
                    text.push_str(&self.text_of(found)?);
                    text.push(' ');
                    if text.len() > LONGEST_TEXT {
                        return Err(Fault::TooLong);
                    }
                }
                text
            }
            Some(value) => self.text(value)?,
            None => String::new(),
        };
        let mut wanted: Vec<&str> = text.split(is_space).filter(|id| !id.is_empty()).collect();
        wanted.sort_unstable();
        wanted.dedup();
        let document = self.document;
        let root = document.root_of(place.here.node);
        let mut found = Vec::new();
        for node in document.descendants(root) {
            self.spend(1)?;
            let element = document.element(node);
            let id = element.and_then(|element| element.attribute("id"));
            if let Some(place) = id.and_then(|id| wanted.binary_search(&id).ok()) {
                wanted.remove(place);
                found.push(Found {
                    node,
                    attribute: None,
                });
            }
        }
        Ok(Value::Nodes(found))
    }

    fn speaks(&self, node: NodeId, wanted: &str) -> bool {
        let mut elements = self
            .document
            .up(node)
            .filter_map(|id| self.document.element(id));
        let own = elements.find_map(|element| {
            let mut all = element.attributes.iter();
            let found = all.find(|held| {
                *held.name == *"xml:lang"
                    || *held.name == *"lang"
                        && (held.space == AttributeSpace::Xml
                            || held.space == AttributeSpace::None && element.space == Space::Html)
            });
            found.map(|held| held.value.to_ascii_lowercase())
        });
        own.is_some_and(|own| {
            let rest = own.strip_prefix(wanted);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        })
    }
}

fn after(document: &Document, node: NodeId) -> impl Iterator<Item = NodeId> {
    let next = |id: NodeId| document.up(id).find_map(|up| document.node(up).next);
    let first = next(node);
    core::iter::successors(first, move |id| {
        document.node(*id).first.or_else(|| next(*id))
    })
}

fn before(document: &Document, node: NodeId) -> impl Iterator<Item = NodeId> {
    let deepest = |id: NodeId| {
        let down = core::iter::successors(Some(id), |id| document.node(*id).last);
        down.last().unwrap_or(id)
    };
    let previous = move |id: NodeId| match document.node(id).previous {
        Some(previous) => Some((deepest(previous), false)),
        None => document.parent(id).map(|parent| (parent, true)),
    };
    let mut above = document.parent(node);
    let steps = core::iter::successors(previous(node), move |(id, _)| previous(*id));
    steps.filter_map(move |(id, is_up)| {
        if is_up && Some(id) == above {
            above = document.parent(id);
            return None;
        }
        Some(id)
    })
}

fn fits(document: &Document, found: Found, test: &Test, space: Option<&str>) -> bool {
    let content = &document.node(found.node).content;
    if let Some(place) = found.attribute {
        let Content::Element(element) = content else {
            return false;
        };
        let held = &element.attributes[place];
        return match test {
            Test::Any => held.space != AttributeSpace::XmlNs,
            Test::Name(prefix, name) => {
                let is_named = |name: &String| {
                    let is_loose = element.space == Space::Html && prefix.is_none();
                    *held.name == **name || is_loose && *held.name == *name.to_ascii_lowercase()
                };
                let has_space = match space {
                    Some(space) => attribute_address(held.space) == space,
                    None => name.is_none() || held.space == AttributeSpace::None,
                };
                held.space != AttributeSpace::XmlNs
                    && has_space
                    && name.as_ref().is_none_or(is_named)
            }
            _ => false,
        };
    }
    match (test, content) {
        (Test::Any, content) => !matches!(content, Content::Doctype { .. }),
        (Test::Text, Content::Text(_)) | (Test::Comment, Content::Comment(_)) => true,
        (Test::Instruction(wanted), Content::Instruction { target, .. }) => {
            wanted.as_ref().is_none_or(|wanted| wanted == target)
        }
        (Test::Name(_, name), Content::Element(element)) => {
            let Some(name) = name else {
                return space.is_none_or(|space| address(element.space) == space);
            };
            match space {
                Some(space) => address(element.space) == space && *element.name == **name,
                None => element.space == Space::Html && element.name.eq_ignore_ascii_case(name),
            }
        }
        _ => false,
    }
}

fn name_part<'a>(document: &'a Document, found: Found, part: &str) -> &'a str {
    let content = &document.node(found.node).content;
    let (space, name) = match content {
        Content::Element(element) => match found.attribute {
            Some(place) => {
                let held = &element.attributes[place];
                (attribute_address(held.space), &*held.name)
            }
            None => (address(element.space), &*element.name),
        },
        Content::Instruction { target, .. } => ("", target.as_str()),
        _ => ("", ""),
    };
    if part == "namespace-uri" { space } else { name }
}

fn compared(pair: Pair, one: &Value, two: &Value) -> bool {
    let number = |value: &Value| match value {
        Value::Number(number) => *number,
        Value::Truth(is_true) => f64::from(u8::from(*is_true)),
        Value::Text(text) => number_in(text),
        Value::Nodes(_) => f64::NAN,
    };
    let order = || number(one).partial_cmp(&number(two));
    match pair {
        Pair::Equal | Pair::Unequal => {
            let is_same = match (one, two) {
                (Value::Truth(_), _) | (_, Value::Truth(_)) => one.is_true() == two.is_true(),
                (Value::Text(one), Value::Text(two)) => one == two,
                _ => order() == Some(Ordering::Equal),
            };
            is_same == (pair == Pair::Equal)
        }
        Pair::Less => order().is_some_and(Ordering::is_lt),
        Pair::LessOrEqual => order().is_some_and(Ordering::is_le),
        Pair::More => order().is_some_and(Ordering::is_gt),
        _ => order().is_some_and(Ordering::is_ge),
    }
}

impl Value {
    #[must_use]
    pub fn is_true(&self) -> bool {
        match self {
            Self::Nodes(found) => !found.is_empty(),
            Self::Number(number) => *number != 0.0 && !number.is_nan(),
            Self::Text(text) => !text.is_empty(),
            Self::Truth(is_true) => *is_true,
        }
    }
}
