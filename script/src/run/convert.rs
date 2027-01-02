use super::{Done, Engine, Hint, Known, Mistake};
use crate::atoms::Atom;
use crate::heap::{ObjectRef, TextRef, Value};
use crate::letters::Letters;
use crate::names;
use crate::numbers;
use crate::object::Kind;
use alloc::string::String;

impl Engine {
    #[must_use]
    pub fn is_true(&self, value: Value) -> bool {
        match value {
            Value::Bool(value) => value,
            Value::Number(number) => !(number == 0.0 || number.is_nan()),
            Value::Text(text) => self.heap.length(text) != 0,
            Value::Big(big) => !self.heap.in_big(big).is_zero(),
            Value::Object(_) | Value::Symbol(_) => true,
            Value::Undefined | Value::Null | Value::Hole | Value::Cell(_) => false,
        }
    }

    #[must_use]
    pub fn type_of(&self, value: Value) -> Atom {
        match value {
            Value::Undefined | Value::Hole | Value::Cell(_) => names::UNDEFINED,
            Value::Bool(_) => names::BOOLEAN,
            Value::Number(_) => names::NUMBER,
            Value::Text(_) => names::STRING,
            Value::Symbol(_) => names::SYMBOL,
            Value::Big(_) => names::BIGINT,
            Value::Object(_) if self.is_callable(value) => names::FUNCTION,
            Value::Null | Value::Object(_) => names::OBJECT,
        }
    }

    pub fn to_primitive(&mut self, value: Value, hint: Hint) -> Done<Value> {
        if !matches!(value, Value::Object(_)) {
            return Ok(value);
        }
        let method = self.get(value, names::TO_PRIMITIVE)?;
        if !method.is_nothing() {
            let hint = match hint {
                Hint::Any => names::DEFAULT,
                Hint::Number => names::NUMBER,
                Hint::Text => names::STRING,
            };
            let hint = self.heap.atom_text(hint);
            let result = self.call(method, value, &[hint])?;
            if !matches!(result, Value::Object(_)) {
                return Ok(result);
            }
            let text = "Cannot convert object to primitive value";
            return Err(self.mistake(Mistake::Type, text));
        }
        let order = if hint == Hint::Text {
            [names::TO_STRING, names::VALUE_OF]
        } else {
            [names::VALUE_OF, names::TO_STRING]
        };
        for name in order {
            let method = self.get(value, name)?;
            if self.is_callable(method) {
                let result = self.call(method, value, &[])?;
                if !matches!(result, Value::Object(_)) {
                    return Ok(result);
                }
            }
        }
        Err(self.mistake(Mistake::Type, "Cannot convert object to primitive value"))
    }

    pub fn to_number(&mut self, value: Value) -> Done<f64> {
        match value {
            Value::Number(number) => Ok(number),
            Value::Undefined | Value::Hole | Value::Cell(_) => Ok(f64::NAN),
            Value::Null => Ok(0.0),
            Value::Bool(value) => Ok(f64::from(u8::from(value))),
            Value::Text(text) => Ok(numbers::from_letters(&self.heap.letters(text))),
            Value::Symbol(_) => {
                Err(self.mistake(Mistake::Type, "Cannot convert a Symbol value to a number"))
            }
            Value::Big(_) => {
                Err(self.mistake(Mistake::Type, "Cannot convert a BigInt value to a number"))
            }
            Value::Object(_) => {
                let value = self.to_primitive(value, Hint::Number)?;
                self.to_number(value)
            }
        }
    }

    pub fn to_numeric(&mut self, value: Value) -> Done<Value> {
        let value = self.to_primitive(value, Hint::Number)?;
        if let Value::Big(_) = value {
            return Ok(value);
        }
        self.to_number(value).map(Value::Number)
    }

    pub fn to_whole(&mut self, value: Value) -> Done<f64> {
        self.to_number(value).map(numbers::to_whole)
    }

    pub fn to_length(&mut self, value: Value) -> Done<f64> {
        let whole = self.to_whole(value)?;
        Ok(whole.clamp(0.0, 9_007_199_254_740_991.0))
    }

    pub fn to_index(&mut self, value: Value) -> Done<usize> {
        let whole = self.to_whole(value)?;
        if !(0.0..=9_007_199_254_740_991.0).contains(&whole) {
            return Err(self.mistake(Mistake::Range, "Invalid index"));
        }
        Ok(numbers::to_usize(whole))
    }

    pub fn place_in(&mut self, value: Value, length: f64, other: f64) -> Done<f64> {
        if value == Value::Undefined {
            return Ok(other);
        }
        let whole = self.to_whole(value)?;
        Ok(if whole < 0.0 {
            (length + whole).max(0.0)
        } else {
            whole.min(length)
        })
    }

    pub fn length_of(&mut self, object: ObjectRef) -> Done<f64> {
        let here = self.heap.object(object);
        if let Kind::Array = here.kind {
            return Ok(here.length.into());
        }
        let length = self.get(Value::Object(object), names::LENGTH)?;
        self.to_length(length)
    }

    pub fn to_text(&mut self, value: Value) -> Done<TextRef> {
        let name = match value {
            Value::Text(text) => return Ok(text),
            Value::Undefined | Value::Hole | Value::Cell(_) => names::UNDEFINED,
            Value::Null => names::NULL,
            Value::Bool(true) => names::TRUE,
            Value::Bool(false) => names::FALSE,
            Value::Number(number) => {
                if let Some(index) = numbers::to_index(number)
                    && index < 10
                {
                    let digit = self.heap.unit(48 + u16::try_from(index).unwrap_or(0));
                    return self.to_text(digit);
                }
                return Ok(self.heap.text_ref(numbers::letters_of(number)));
            }
            Value::Big(big) => {
                let text = self.heap.in_big(big).in_radix(10);
                return Ok(self.heap.text_ref(Letters::of(&text)));
            }
            Value::Symbol(_) => {
                let text = "Cannot convert a Symbol value to a string";
                return Err(self.mistake(Mistake::Type, text));
            }
            Value::Object(_) => {
                let value = self.to_primitive(value, Hint::Text)?;
                return self.to_text(value);
            }
        };
        match self.heap.atom_text(name) {
            Value::Text(text) => Ok(text),
            _ => Ok(self.heap.text_ref(Letters::narrow(&[]))),
        }
    }

    pub fn letters(&mut self, value: Value) -> Done<Letters> {
        let text = self.to_text(value)?;
        Ok(self.heap.letters(text))
    }

    pub fn to_object(&mut self, value: Value) -> Done<ObjectRef> {
        let (known, kind) = match value {
            Value::Object(object) => return Ok(object),
            Value::Text(text) => (Known::Text, Kind::Text(text)),
            Value::Number(number) => (Known::Number, Kind::Number(number)),
            Value::Bool(value) => (Known::Bool, Kind::Bool(value)),
            Value::Symbol(atom) => (Known::Symbol, Kind::Symbol(atom)),
            Value::Big(big) => (Known::Big, Kind::Big(big)),
            _ => {
                let text = "Cannot convert undefined or null to object";
                return Err(self.mistake(Mistake::Type, text));
            }
        };
        let prototype = self.known(known);
        Ok(self.heap.plain(Some(prototype), kind))
    }

    pub fn describe(&mut self, value: Value) -> String {
        match value {
            Value::Symbol(atom) => {
                let text = self.heap.atoms.letters(atom).text();
                alloc::format!("Symbol({text})")
            }
            Value::Object(_) if self.is_callable(value) => "function".into(),
            Value::Object(object) => match self.heap.object(object).kind {
                Kind::Array => "[object Array]".into(),
                _ => "#<Object>".into(),
            },
            Value::Text(text) => {
                let letters = self.heap.letters(text);
                letters.part(0..letters.len().min(100)).text()
            }
            _ => self
                .letters(value)
                .map_or_else(|_| String::new(), |letters| letters.text()),
        }
    }
}
