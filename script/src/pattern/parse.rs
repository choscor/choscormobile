use super::Problem;
use super::sets::{Ranges, Set, property, shorthand};
use crate::letters::{Builder, Letters};
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

#[derive(Debug)]
pub enum Node {
    Empty,
    Letter(u32, bool),
    Any(bool),
    Set(Rc<Set>, bool),
    Start(bool),
    End(bool),
    Edge(bool, bool),
    Group(Box<Self>, Option<u32>),
    Back(Vec<u32>, bool),
    Look {
        node: Box<Self>,
        is_behind: bool,
        is_not: bool,
    },
    Many {
        node: Box<Self>,
        min: usize,
        max: usize,
        is_lazy: bool,
        groups: (usize, usize),
    },
    All(Vec<Self>),
    Either(Vec<Self>),
}

pub struct Parsed {
    pub node: Node,
    pub groups: usize,
    pub names: Vec<(Letters, u32)>,
    pub is_unicode: bool,
}

#[derive(Clone, Copy, Default)]
struct Modes {
    is_loose: bool,
    is_many_lines: bool,
    is_dot_all: bool,
}

#[expect(clippy::struct_excessive_bools)]
struct Reader<'a> {
    body: &'a Letters,
    at: usize,
    modes: Modes,
    is_unicode: bool,
    has_sets: bool,
    is_check: bool,
    groups: u32,
    all_groups: u32,
    has_names: bool,
    names: Vec<(Letters, u32)>,
    names_here: Vec<Letters>,
    wanted: Vec<Letters>,
    depth: u32,
}

type Read<T> = Result<T, Problem>;

enum Item {
    Letter(u32),
    Set(Set),
}

const fn is(letter: char) -> u32 {
    letter as u32
}

const DEEPEST: u32 = 200;
const BAD_ESCAPE: Problem = "Invalid escape";

pub fn read(body: &Letters, flags: &Letters, is_check: bool) -> Read<Parsed> {
    let mut reader = Reader {
        body,
        at: 0,
        modes: Modes::default(),
        is_unicode: false,
        has_sets: false,
        is_check,
        groups: 1,
        all_groups: 1,
        has_names: false,
        names: Vec::new(),
        names_here: Vec::new(),
        wanted: Vec::new(),
        depth: 0,
    };
    let mut seen = Vec::new();
    for flag in flags.units() {
        if seen.contains(&flag) {
            return Err("Invalid flags");
        }
        seen.push(flag);
        match char::from_u32(flag.into()) {
            Some('d' | 'g' | 'y') => {}
            Some('i') => reader.modes.is_loose = true,
            Some('m') => reader.modes.is_many_lines = true,
            Some('s') => reader.modes.is_dot_all = true,
            Some('u') if !reader.is_unicode => reader.is_unicode = true,
            Some('v') if !reader.is_unicode => {
                reader.is_unicode = true;
                reader.has_sets = true;
            }
            _ => return Err("Invalid flags"),
        }
    }
    reader.look_ahead();
    let node = reader.either()?;
    if reader.at < body.len() {
        return Err("Unmatched ')'");
    }
    for name in &reader.wanted {
        if !reader.names.iter().any(|(known, _)| known == name) {
            return Err("Invalid named capture referenced");
        }
    }
    Ok(Parsed {
        node,
        groups: reader.all_groups as usize,
        names: reader.names,
        is_unicode: reader.is_unicode,
    })
}

impl Reader<'_> {
    fn look_ahead(&mut self) {
        let unit = |place| self.body.at(place).map(u32::from);
        let (mut place, mut is_in_class) = (0, false);
        while let Some(letter) = unit(place) {
            match char::from_u32(letter) {
                Some('\\') => place += 1,
                Some('[') => is_in_class = true,
                Some(']') => is_in_class = false,
                Some('(') if !is_in_class => {
                    let is_named = unit(place + 1) == Some(is('?'))
                        && unit(place + 2) == Some(is('<'))
                        && !matches!(unit(place + 3), Some(0x3D | 0x21));
                    if is_named {
                        self.has_names = true;
                    }
                    if is_named || unit(place + 1) != Some(is('?')) {
                        self.all_groups += 1;
                    }
                }
                _ => {}
            }
            place += 1;
        }
    }

    fn peek(&self) -> Option<u32> {
        if self.is_unicode {
            return self.body.letter_at(self.at).map(|(letter, _)| letter);
        }
        self.body.at(self.at).map(u32::from)
    }

    fn take(&mut self) -> Option<u32> {
        let letter = self.peek()?;
        self.at += if letter > 0xFFFF { 2 } else { 1 };
        Some(letter)
    }

    fn eat(&mut self, text: &str) -> bool {
        let is_here = text
            .bytes()
            .enumerate()
            .all(|(step, byte)| self.body.at(self.at + step) == Some(byte.into()));
        if is_here {
            self.at += text.len();
        }
        is_here
    }

    fn either(&mut self) -> Read<Node> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("Regular expression too large");
        }
        let outside = core::mem::take(&mut self.names_here);
        let mut names = Vec::new();
        let mut all = Vec::new();
        loop {
            all.push(self.sequence()?);
            names.append(&mut self.names_here);
            if !self.eat("|") {
                break;
            }
        }
        self.names_here = outside;
        let before = self.names_here.len();
        for name in names {
            if self.names_here[..before].contains(&name) {
                return Err("Duplicate capture group name");
            }
            self.names_here.push(name);
        }
        self.depth -= 1;
        Ok(match all.pop() {
            Some(only) if all.is_empty() => only,
            Some(last) => {
                all.push(last);
                Node::Either(all)
            }
            None => Node::Empty,
        })
    }

    fn sequence(&mut self) -> Read<Node> {
        let mut all = Vec::new();
        while let Some(letter) = self.peek() {
            if matches!(char::from_u32(letter), Some('|' | ')')) {
                break;
            }
            let first = self.groups;
            let before = self.names_here.len();
            let node = self.term()?;
            let new = &self.names_here[before..];
            if new
                .iter()
                .any(|name| self.names_here[..before].contains(name))
            {
                return Err("Duplicate capture group name");
            }
            let may_repeat = match &node {
                Node::Start(_) | Node::End(_) | Node::Edge(..) => false,
                Node::Look { is_behind, .. } => !is_behind && !self.is_unicode,
                _ => true,
            };
            all.push(self.repeat(node, first, may_repeat)?);
        }
        Ok(match all.pop() {
            Some(only) if all.is_empty() => only,
            Some(last) => {
                all.push(last);
                Node::All(all)
            }
            None => Node::Empty,
        })
    }

    fn count(&mut self) -> Option<usize> {
        let mut value = None;
        while let Some(unit) = self.body.at(self.at)
            && let Some(digit) = char::from_u32(unit.into()).and_then(|unit| unit.to_digit(10))
        {
            let old: usize = value.unwrap_or(0);
            value = Some(old.saturating_mul(10).saturating_add(digit as usize));
            self.at += 1;
        }
        value
    }

    fn braces(&mut self) -> Option<(usize, usize)> {
        let start = self.at;
        let counts = (|| {
            if !self.eat("{") {
                return None;
            }
            let min = self.count()?;
            let max = if self.eat(",") {
                self.count().unwrap_or(usize::MAX)
            } else {
                min
            };
            self.eat("}").then_some((min, max))
        })();
        if counts.is_none() {
            self.at = start;
        }
        counts
    }

    fn repeat(&mut self, node: Node, first: u32, may_repeat: bool) -> Read<Node> {
        let counts = if self.eat("*") {
            Some((0, usize::MAX))
        } else if self.eat("+") {
            Some((1, usize::MAX))
        } else if self.eat("?") {
            Some((0, 1))
        } else {
            self.braces()
        };
        let Some((min, max)) = counts else {
            return Ok(node);
        };
        if !may_repeat {
            return Err("Nothing to repeat");
        }
        if min > max {
            return Err("numbers out of order in {} quantifier");
        }
        let is_lazy = self.eat("?");
        Ok(Node::Many {
            node: Box::new(node),
            min,
            max,
            is_lazy,
            groups: (first as usize, self.groups as usize),
        })
    }

    fn term(&mut self) -> Read<Node> {
        let start = self.at;
        let Some(letter) = self.take() else {
            return Ok(Node::Empty);
        };
        let modes = self.modes;
        Ok(match char::from_u32(letter) {
            Some('^') => Node::Start(modes.is_many_lines),
            Some('$') => Node::End(modes.is_many_lines),
            Some('.') => Node::Any(modes.is_dot_all),
            Some('(') => self.group()?,
            Some('[') => {
                let set = if self.has_sets {
                    self.class_with_sets()?
                } else {
                    self.class()?
                };
                Node::Set(Rc::new(set), modes.is_loose)
            }
            Some('\\') => self.escape()?,
            Some('*' | '+' | '?') => return Err("Nothing to repeat"),
            Some('{') => {
                self.at = start;
                if self.is_unicode || self.braces().is_some() {
                    return Err("Nothing to repeat");
                }
                self.at = start + 1;
                Node::Letter(letter, modes.is_loose)
            }
            Some('}' | ']') if self.is_unicode => return Err("Lone quantifier brackets"),
            _ => Node::Letter(letter, modes.is_loose),
        })
    }

    fn close(&mut self) -> Read<()> {
        if self.eat(")") {
            return Ok(());
        }
        Err("Unterminated group")
    }

    fn group(&mut self) -> Read<Node> {
        for (text, is_behind, is_not) in [
            ("?=", false, false),
            ("?!", false, true),
            ("?<=", true, false),
            ("?<!", true, true),
        ] {
            if self.eat(text) {
                let node = Box::new(self.either()?);
                self.close()?;
                return Ok(Node::Look {
                    node,
                    is_behind,
                    is_not,
                });
            }
        }
        let modes = self.modes;
        let mut group = None;
        if self.eat("?<") {
            let name = self.name()?;
            self.names.push((name.clone(), self.groups));
            self.names_here.push(name);
            group = Some(self.groups);
            self.groups += 1;
        } else if self.eat("?") {
            self.modifiers()?;
        } else {
            group = Some(self.groups);
            self.groups += 1;
        }
        let node = self.either()?;
        self.close()?;
        self.modes = modes;
        Ok(Node::Group(Box::new(node), group))
    }

    fn modifiers(&mut self) -> Read<()> {
        let mut seen = Vec::new();
        let (mut is_on, mut has_any) = (true, false);
        loop {
            let letter = self.take().and_then(char::from_u32);
            match letter {
                Some(':') if is_on || has_any => return Ok(()),
                Some('-') if is_on => is_on = false,
                Some(flag @ ('i' | 'm' | 's')) if !seen.contains(&flag) => {
                    seen.push(flag);
                    has_any = true;
                    match flag {
                        'i' => self.modes.is_loose = is_on,
                        'm' => self.modes.is_many_lines = is_on,
                        _ => self.modes.is_dot_all = is_on,
                    }
                }
                _ => return Err("Invalid group"),
            }
        }
    }

    fn name(&mut self) -> Read<Letters> {
        const BAD: Problem = "Invalid capture group name";
        let mut name = Builder::default();
        loop {
            let (mut letter, size) = self.body.letter_at(self.at).ok_or(BAD)?;
            self.at += size;
            if letter == is('>') {
                break;
            }
            if letter == is('\\') {
                if !self.eat("u") {
                    return Err(BAD);
                }
                letter = self.unicode(true).ok_or(BAD)?;
            }
            let is_first = name.is_empty();
            let is_fine = char::from_u32(letter).is_some_and(|letter| {
                if is_first {
                    crate::lexer::starts_name(letter)
                } else {
                    crate::lexer::continues_name(letter)
                }
            });
            if !is_fine {
                return Err(BAD);
            }
            name.push_letter(letter);
        }
        if name.is_empty() {
            return Err(BAD);
        }
        Ok(name.finish())
    }

    fn hex(&mut self, count: usize) -> Option<u32> {
        let mut value = 0;
        for step in 0..count {
            let unit = self.body.at(self.at + step)?;
            value = value * 16 + char::from_u32(unit.into())?.to_digit(16)?;
        }
        self.at += count;
        Some(value)
    }

    fn unicode(&mut self, is_unicode: bool) -> Option<u32> {
        let start = self.at;
        if is_unicode && self.eat("{") {
            let mut value = 0_u32;
            let mut count = 0;
            while let Some(digit) = self.hex(1) {
                value = value.saturating_mul(16).saturating_add(digit);
                count += 1;
            }
            if count > 0 && value <= 0x10_FFFF && self.eat("}") {
                return Some(value);
            }
            self.at = start;
            return None;
        }
        let high = self.hex(4)?;
        let after = self.at;
        if is_unicode
            && (0xD800..0xDC00).contains(&high)
            && self.eat("\\u")
            && let Some(low) = self.hex(4)
            && (0xDC00..0xE000).contains(&low)
        {
            return Some(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00));
        }
        self.at = after;
        Some(high)
    }

    fn escape(&mut self) -> Read<Node> {
        let is_loose = self.modes.is_loose;
        let letter = self.peek().ok_or("\\ at end of pattern")?;
        match char::from_u32(letter) {
            Some(edge @ ('b' | 'B')) => {
                self.at += 1;
                return Ok(Node::Edge(edge == 'B', is_loose));
            }
            Some('k') if self.is_unicode || self.has_names => {
                self.at += 1;
                if !self.eat("<") {
                    return Err("Invalid named reference");
                }
                let name = self.name()?;
                self.wanted.push(name.clone());
                let all = self.named_groups(&name);
                return Ok(Node::Back(all, is_loose));
            }
            Some('1'..='9') => {
                let start = self.at;
                let group = self.count().and_then(|group| u32::try_from(group).ok());
                if let Some(group) = group
                    && group < self.all_groups
                {
                    return Ok(Node::Back(Vec::from([group]), is_loose));
                }
                if self.is_unicode {
                    return Err(BAD_ESCAPE);
                }
                self.at = start;
            }
            _ => {}
        }
        Ok(match self.item(false)? {
            Item::Letter(letter) => Node::Letter(letter, is_loose),
            Item::Set(set) => Node::Set(Rc::new(set), is_loose),
        })
    }

    fn named_groups(&self, name: &Letters) -> Vec<u32> {
        let mut all = Vec::new();
        let mut group = 0;
        let mut ahead = Reader {
            body: self.body,
            at: 0,
            modes: self.modes,
            is_unicode: self.is_unicode,
            has_sets: self.has_sets,
            is_check: true,
            groups: 1,
            all_groups: self.all_groups,
            has_names: true,
            names: Vec::new(),
            names_here: Vec::new(),
            wanted: Vec::new(),
            depth: 0,
        };
        let mut is_in_class = false;
        while let Some(unit) = self.body.at(ahead.at) {
            ahead.at += 1;
            match char::from_u32(unit.into()) {
                Some('\\') => ahead.at += 1,
                Some('[') => is_in_class = true,
                Some(']') => is_in_class = false,
                Some('(') if !is_in_class => {
                    let start = ahead.at;
                    if !ahead.eat("?") {
                        group += 1;
                    } else if ahead.eat("<") && !ahead.eat("=") && !ahead.eat("!") {
                        group += 1;
                        if ahead.name().is_ok_and(|found| found == *name) {
                            all.push(group);
                        }
                    }
                    ahead.at = start;
                }
                _ => {}
            }
        }
        all
    }

    fn item(&mut self, is_in_class: bool) -> Read<Item> {
        let letter = self.take().ok_or("\\ at end of pattern")?;
        let is_unicode = self.is_unicode;
        if let Some(ranges) = shorthand(letter, is_unicode && self.modes.is_loose) {
            return Ok(Item::Set(Set {
                ranges,
                ..Set::default()
            }));
        }
        let plain = |letter: u32| Ok(Item::Letter(letter));
        match char::from_u32(letter) {
            Some('t') => plain(9),
            Some('n') => plain(10),
            Some('v') => plain(11),
            Some('f') => plain(12),
            Some('r') => plain(13),
            Some('b') if is_in_class => plain(8),
            Some('-') if is_in_class && is_unicode => plain(letter),
            Some('0') if !self.digit_next() => plain(0),
            Some('c') => {
                let next = self.peek().unwrap_or(0);
                let is_letter = matches!(next, 0x41..=0x5A | 0x61..=0x7A);
                let is_odd = is_in_class && !is_unicode && matches!(next, 0x30..=0x39 | 0x5F);
                if is_letter || is_odd {
                    self.at += 1;
                    return plain(next % 32);
                }
                if is_unicode {
                    return Err("Invalid unicode escape");
                }
                self.at -= 1;
                plain(is('\\'))
            }
            Some('x') => match self.hex(2) {
                Some(value) => plain(value),
                None if is_unicode => Err(BAD_ESCAPE),
                None => plain(letter),
            },
            Some('u') => match self.unicode(is_unicode) {
                Some(value) => plain(value),
                None if is_unicode => Err("Invalid Unicode escape"),
                None => plain(letter),
            },
            Some(kind @ ('p' | 'P')) if is_unicode => self.property(kind == 'P'),
            Some('0'..='7') if !is_unicode => {
                let mut value = letter - is('0');
                while let Some(next @ 0x30..=0x37) = self.peek()
                    && value * 8 + next - 0x30 < 256
                {
                    value = value * 8 + next - 0x30;
                    self.at += 1;
                }
                plain(value)
            }
            Some('k') if self.has_names => Err("Invalid named reference"),
            Some(
                '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|'
                | '/',
            ) => plain(letter),
            _ if is_unicode => Err(BAD_ESCAPE),
            _ => plain(letter),
        }
    }

    fn digit_next(&self) -> bool {
        matches!(self.peek(), Some(0x30..=0x39))
    }

    fn property(&mut self, is_not: bool) -> Read<Item> {
        const BAD: Problem = "Invalid property name";
        if !self.eat("{") {
            return Err(BAD);
        }
        let start = self.at;
        while self.take().ok_or(BAD)? != is('}') {}
        let name = self.body.part(start..self.at - 1).text();
        let ranges = property(&name, self.is_check).ok_or(BAD)?;
        let ranges = if is_not { ranges.inverted() } else { ranges };
        Ok(Item::Set(Set {
            ranges,
            ..Set::default()
        }))
    }

    fn class_item(&mut self) -> Read<Item> {
        let letter = self.take().ok_or("Unterminated character class")?;
        if letter == is('\\') {
            return self.item(true);
        }
        Ok(Item::Letter(letter))
    }

    fn class(&mut self) -> Read<Set> {
        let mut set = Set {
            is_not: self.eat("^"),
            ..Set::default()
        };
        loop {
            if self.eat("]") {
                set.ranges.settle();
                return Ok(set);
            }
            let first = self.class_item()?;
            if self.peek() != Some(is('-')) || self.body.at(self.at + 1) == Some(0x5D) {
                match first {
                    Item::Letter(letter) => set.ranges.add(letter, letter),
                    Item::Set(inner) => set.ranges.join(&inner.ranges),
                }
                continue;
            }
            self.at += 1;
            let second = self.class_item()?;
            match (first, second) {
                (Item::Letter(first), Item::Letter(last)) => {
                    if first > last {
                        return Err("Range out of order in character class");
                    }
                    set.ranges.add(first, last);
                }
                _ if self.is_unicode => return Err("Invalid character class"),
                (first, second) => {
                    set.ranges.add(is('-'), is('-'));
                    for item in [first, second] {
                        match item {
                            Item::Letter(letter) => set.ranges.add(letter, letter),
                            Item::Set(inner) => set.ranges.join(&inner.ranges),
                        }
                    }
                }
            }
        }
    }

    fn operand(&mut self) -> Read<Item> {
        const BAD: Problem = "Invalid character in character class";
        if self.eat("[") {
            self.depth += 1;
            if self.depth > DEEPEST {
                return Err("Regular expression too large");
            }
            let set = self.class_with_sets()?;
            self.depth -= 1;
            return Ok(Item::Set(set));
        }
        if self.eat("\\q{") {
            return self.texts().map(Item::Set);
        }
        let letter = self.peek().ok_or("Unterminated character class")?;
        let here = char::from_u32(letter).filter(char::is_ascii);
        if letter == is('\\') {
            self.at += 1;
            if let Some(next) = self.peek().and_then(char::from_u32)
                && "&-!#%,:;<=>@`~".contains(next)
            {
                self.at += 1;
                return Ok(Item::Letter(next.into()));
            }
            return self.item(true);
        }
        if here.is_some_and(|letter| "()[]{}/-|".contains(letter)) {
            return Err(BAD);
        }
        let is_twice = self.body.at(self.at + 1).map(u32::from) == Some(letter);
        if is_twice && here.is_some_and(|letter| "&!#$%*+,.:;<=>?@^`~".contains(letter)) {
            return Err("Invalid set operation in character class");
        }
        self.take();
        Ok(Item::Letter(letter))
    }

    fn texts(&mut self) -> Read<Set> {
        let mut set = Set::default();
        loop {
            let mut text = Builder::default();
            let mut count = 0;
            let mut last = 0;
            let is_over = loop {
                let letter = self.take().ok_or(BAD_ESCAPE)?;
                match char::from_u32(letter) {
                    Some('}') => break true,
                    Some('|') => break false,
                    _ => {}
                }
                last = letter;
                if letter == is('\\') {
                    last = match self.item(true)? {
                        Item::Letter(letter) => letter,
                        Item::Set(_) => return Err(BAD_ESCAPE),
                    };
                }
                count += 1;
                text.push_letter(last);
            };
            if count == 1 {
                set.ranges.add(last, last);
            } else {
                set.texts.push(text.finish());
            }
            if is_over {
                set.ranges.settle();
                return Ok(set);
            }
        }
    }

    fn whole(&mut self, item: Item) -> Set {
        let mut set = match item {
            Item::Letter(letter) => Set {
                ranges: Ranges::of(&[(letter, letter)]),
                ..Set::default()
            },
            Item::Set(set) => set,
        };
        if self.modes.is_loose && !self.is_check {
            set.ranges.close_over_case();
        }
        set
    }

    fn class_with_sets(&mut self) -> Read<Set> {
        let is_not = self.eat("^");
        let mut set = Set::default();
        let mut is_first = true;
        let mut operation = None;
        while !self.eat("]") {
            if !is_first {
                let next = if self.eat("--") {
                    Some('-')
                } else if self.eat("&&") {
                    Some('&')
                } else {
                    None
                };
                if operation.is_some_and(|known| known != next) {
                    return Err("Invalid set operation in character class");
                }
                operation = Some(next);
            }
            let item = self.operand()?;
            let action = operation.flatten();
            if action.is_none()
                && let Item::Letter(first) = item
                && self.peek() == Some(is('-'))
                && self.body.at(self.at + 1) != Some(0x2D)
            {
                self.at += 1;
                let Item::Letter(last) = self.operand()? else {
                    return Err("Invalid character class");
                };
                if first > last {
                    return Err("Range out of order in character class");
                }
                set.ranges.add(first, last);
                is_first = false;
                continue;
            }
            let item = self.whole(item);
            match action {
                None => {
                    set.ranges.join(&item.ranges);
                    set.texts.extend(item.texts);
                }
                Some('-') => {
                    set.ranges.settle();
                    set.ranges = set.ranges.common(&item.ranges.inverted());
                    set.texts.retain(|text| !item.texts.contains(text));
                }
                Some(_) => {
                    set.ranges.settle();
                    set.ranges = set.ranges.common(&item.ranges);
                    set.texts.retain(|text| item.texts.contains(text));
                }
            }
            is_first = false;
        }
        set.ranges.settle();
        if is_not {
            if !set.texts.is_empty() {
                return Err("Negated character class may contain strings");
            }
            if self.modes.is_loose && !self.is_check {
                set.ranges.close_over_case();
            }
            set.ranges = set.ranges.inverted();
        }
        set.texts.sort_by_key(|text| usize::MAX - text.len());
        set.texts.dedup();
        Ok(set)
    }
}
