use super::steps::Here;
use super::{Done, Engine, Known, Thrown};
use crate::heap::{ObjectRef, Value};
use crate::lexer::Problem;
use crate::names;
use crate::object::Kind;
use crate::shape::Flags;
use alloc::format;
use alloc::string::String;
use core::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mistake {
    Plain,
    Type,
    Range,
    Syntax,
    Reference,
    Address,
}

const MOST_LINES: usize = 10;

impl Engine {
    pub fn mistake(&mut self, mistake: Mistake, text: &str) -> Thrown {
        let known = match mistake {
            Mistake::Plain => Known::Error,
            Mistake::Type => Known::TypeError,
            Mistake::Range => Known::RangeError,
            Mistake::Syntax => Known::SyntaxError,
            Mistake::Reference => Known::ReferenceError,
            Mistake::Address => Known::AddressError,
        };
        let prototype = self.known(known);
        let text = self.heap.str(text);
        Thrown::Value(Value::Object(self.error_from(prototype, Some(text))))
    }

    pub fn error_from(&mut self, prototype: ObjectRef, text: Option<Value>) -> ObjectRef {
        let error = self.heap.plain(Some(prototype), Kind::Error);
        if let Some(text) = text {
            self.heap
                .add_slot(error, names::MESSAGE, text, Flags::HIDDEN);
        }
        let name = match self.get_plain(prototype, names::NAME) {
            Some(Value::Text(name)) => self.heap.letters(name).text(),
            _ => "Error".into(),
        };
        let message = match text {
            Some(Value::Text(text)) => self.heap.letters(text).text(),
            _ => String::new(),
        };
        let head = if message.is_empty() {
            name
        } else {
            format!("{name}: {message}")
        };
        let stack = self.trail();
        let stack = self.heap.str(&format!("{head}{stack}"));
        self.heap
            .add_slot(error, names::STACK, stack, Flags::HIDDEN);
        error
    }

    fn get_plain(&self, object: ObjectRef, name: crate::atoms::Atom) -> Option<Value> {
        let mut next = Some(object);
        while let Some(object) = next {
            if let Some(value) = self.own_data(object, name) {
                return Some(value);
            }
            next = self.heap.shapes.prototype(self.heap.object(object).shape);
        }
        None
    }

    fn trail(&self) -> String {
        let mut text = String::new();
        for frame in self.frames.iter().rev().take(MOST_LINES) {
            let code = &frame.code;
            let (line, column) = code.text.line(code.place(frame.at.saturating_sub(1)));
            let place = format!("{}:{line}:{column}", code.text.name);
            let name = code.name.map(|name| self.heap.atoms.letters(name).text());
            match name.filter(|name| !name.is_empty()) {
                Some(name) => write!(text, "\n    at {name} ({place})").ok(),
                None => write!(text, "\n    at {place}").ok(),
            };
        }
        text
    }

    pub fn syntax_error(&mut self, problem: Problem, name: &str, source: &str) -> Thrown {
        let text = crate::code::Text {
            name: name.into(),
            source: source.into(),
        };
        let (line, column) = text.line(problem.place);
        let thrown = self.mistake(Mistake::Syntax, problem.reason);
        if let Thrown::Value(Value::Object(error)) = thrown {
            let stack = format!(
                "SyntaxError: {}\n    at {name}:{line}:{column}",
                problem.reason
            );
            let stack = self.heap.str(&stack);
            self.define_value(error, names::STACK, stack, Flags::HIDDEN)
                .ok();
        }
        thrown
    }

    pub(crate) fn too_early(&mut self, here: &Here) -> Thrown {
        self.save(here);
        let text = "Cannot access a variable before initialization";
        self.mistake(Mistake::Reference, text)
    }

    pub(crate) fn too_deep(&mut self) -> Thrown {
        self.mistake(Mistake::Range, "Maximum call stack size exceeded")
    }

    pub(crate) fn not_callable(&mut self, value: Value) -> Thrown {
        let name = self.source_of_call();
        let text = match name {
            Some(name) => format!("{name} is not a function"),
            None => format!("{} is not a function", self.describe(value)),
        };
        self.mistake(Mistake::Type, &text)
    }

    fn source_of_call(&self) -> Option<String> {
        let frame = self.frames.last()?;
        let text = &frame.code.text.source;
        let place = frame.code.place(frame.at.saturating_sub(1)) as usize;
        let before = text.get(..place)?;
        let is_part = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'$');
        let start = before.bytes().rposition(|byte| !is_part(byte));
        let name = before.get(start.map_or(0, |at| at + 1)..)?;
        (!name.is_empty() && name.len() < 80).then(|| name.into())
    }

    pub(crate) fn not_a_constructor(&mut self, value: Value) -> Thrown {
        let text = format!("{} is not a constructor", self.describe(value));
        self.mistake(Mistake::Type, &text)
    }

    pub fn explain(&mut self, thrown: Thrown) -> String {
        let value = match thrown {
            Thrown::Value(value) | Thrown::Return(value) => value,
            Thrown::Stop(stop) => return format!("{stop:?}"),
        };
        if let Value::Object(object) = value {
            let parts: Done<_> = (|| {
                let stack = self.get(value, names::STACK)?;
                if matches!(self.heap.object(object).kind, Kind::Error)
                    && let Value::Text(stack) = stack
                {
                    return Ok(self.heap.letters(stack).text());
                }
                Ok(self.letters(value)?.text())
            })();
            return parts.unwrap_or_else(|_| "an unreadable error".into());
        }
        self.describe(value)
    }
}
