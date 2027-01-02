use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::Customs;
use crate::css::properties::Style;
use crate::css::shorthands::{Declaration, Stated};
use crate::css::tokens::{Cursor, Token};

const LONGEST: usize = 1 << 16;
const DEEPEST: usize = 32;

type Lookup<'l> = &'l dyn Fn(&str) -> Option<Rc<str>>;

#[must_use]
pub fn substitute(source: &str, lookup: Lookup<'_>) -> Option<String> {
    substitute_within(source, lookup, DEEPEST)
}

fn substitute_within(source: &str, lookup: Lookup<'_>, depth: usize) -> Option<String> {
    let depth = depth.checked_sub(1)?;
    let mut text = String::new();
    let mut cursor = Cursor::new(source);
    loop {
        let start = cursor.place();
        let Some(token) = cursor.token() else {
            return Some(text);
        };
        let Token::Function(name) = &token else {
            text.push_str(cursor.since(start));
            continue;
        };
        let is_variable = name.eq_ignore_ascii_case("var");
        if !is_variable && !name.eq_ignore_ascii_case("env") {
            text.push_str(cursor.since(start));
            continue;
        }
        let mut inside = cursor.inside('(');
        let name = inside.word()?;
        let found = if is_variable {
            lookup(&name)
        } else {
            name.starts_with("safe-area-").then(|| Rc::from("0px"))
        };
        while !is_variable && !inside.is_finished() && inside.peek() != Some(Token::Mark(',')) {
            inside.solid();
        }
        if let Some(found) = found {
            text.push_str(&found);
        } else {
            inside.eat(',').then_some(())?;
            text.push_str(&substitute_within(inside.rest(), lookup, depth)?);
        }
        if text.len() > LONGEST {
            return None;
        }
    }
}

struct Resolver<'r> {
    stated: Vec<(&'r Rc<str>, Option<&'r Rc<str>>)>,
    above: &'r Customs,
}

impl Resolver<'_> {
    fn of(&self, name: &str, waiting: &[&str]) -> Option<Rc<str>> {
        let Ok(at) = self
            .stated
            .binary_search_by(|(known, _)| (**known).as_ref().cmp(name))
        else {
            return self.above.get(name).map(Rc::clone);
        };
        let (name, source) = self.stated[at];
        let source = source?;
        if !source.contains("var(") && !source.contains("env(") && !source.contains("VAR(") {
            return Some(Rc::clone(source));
        }
        if waiting.contains(&&**name) || waiting.len() > DEEPEST {
            return None;
        }
        let mut waiting = Vec::from(waiting);
        waiting.push(name);
        substitute(source, &|name| self.of(name, &waiting)).map(Rc::from)
    }
}

pub fn resolve<'d>(
    declarations: impl Iterator<Item = &'d Declaration>,
    parent: &Style,
) -> Rc<Customs> {
    let mut stated: Vec<(&Rc<str>, Option<&Rc<str>>)> = Vec::new();
    for declaration in declarations {
        if let Stated::Custom(name, source) = &declaration.stated {
            stated.push((name, source.as_ref()));
        }
    }
    if stated.is_empty() {
        return Rc::clone(&parent.custom);
    }
    stated.reverse();
    stated.sort_by_key(|(name, _)| *name);
    stated.dedup_by(|(one, _), (two, _)| one == two);
    let resolver = Resolver {
        stated,
        above: &parent.custom,
    };
    let mut customs = Customs::clone(&parent.custom);
    for (name, _) in &resolver.stated {
        match resolver.of(name, &[]) {
            Some(value) => {
                customs.insert(Rc::clone(name), value);
            }
            None => {
                customs.remove(*name);
            }
        }
    }
    Rc::new(customs)
}
