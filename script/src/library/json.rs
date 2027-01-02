use super::method;
use crate::heap::{ObjectRef, Value};
use crate::letters::{Builder, Letters};
use crate::names;
use crate::numbers;
use crate::object::Kind;
use crate::run::{Done, Engine, Mistake, Native};
use crate::shape::Flags;
use alloc::string::String;
use alloc::vec::Vec;

static METHODS: &[Native] = &[
    method("parse", 2, |engine, call| {
        let text = engine.argument(call, 0);
        let text = engine.letters(text)?;
        let value = engine.parse_json(&text)?;
        let work = engine.argument(call, 1);
        if !engine.is_callable(work) {
            return Ok(value);
        }
        let holder = engine.new_object();
        engine.define_value(holder, names::EMPTY, value, Flags::ALL)?;
        engine.revive(holder, names::EMPTY, work)
    }),
    method("stringify", 3, |engine, call| {
        let (value, by) = (engine.argument(call, 0), engine.argument(call, 1));
        let space = engine.argument(call, 2);
        engine.json_text(value, by, space)
    }),
    method("rawJSON", 1, |engine, call| {
        let text = engine.argument(call, 0);
        let text = engine.letters(text)?;
        let is_edge = |unit: Option<u16>| matches!(unit, None | Some(0x09 | 0x0A | 0x0D | 0x20));
        let is_bad = is_edge(text.at(0)) || is_edge(text.at(text.len().wrapping_sub(1)));
        if is_bad || matches!(text.at(0), Some(0x5B | 0x7B)) {
            return Err(engine.mistake(Mistake::Syntax, "Invalid value for JSON.rawJSON"));
        }
        engine.parse_json(&text)?;
        let object = engine.heap.plain(None, Kind::Host(0, 0));
        let text = engine.heap.text(text);
        engine.put(object, "rawJSON", text)?;
        engine.close_object(object)?;
        Ok(Value::Object(object))
    }),
    method("isRawJSON", 1, |engine, call| {
        let value = engine.argument(call, 0);
        Ok(Value::Bool(engine.is_raw(value)))
    }),
];

pub fn prepare(engine: &mut Engine) {
    let object = engine.new_object();
    engine.add_methods(object, METHODS);
    engine.add_tag(object, "JSON");
    engine.add_global("JSON", Value::Object(object));
}

struct Reader<'a> {
    text: &'a Letters,
    at: usize,
    depth: u32,
}

struct Writer {
    all: Builder,
    by: Value,
    only: Option<Vec<crate::atoms::Atom>>,
    gap: String,
    indent: String,
    open: Vec<ObjectRef>,
}

const DEEPEST: u32 = 1500;

impl Reader<'_> {
    fn skip(&mut self) -> Option<u8> {
        while matches!(self.text.at(self.at), Some(0x09 | 0x0A | 0x0D | 0x20)) {
            self.at += 1;
        }
        self.text
            .at(self.at)
            .and_then(|unit| u8::try_from(unit).ok())
    }

    fn eat(&mut self, text: &str) -> bool {
        let is_here = text
            .bytes()
            .enumerate()
            .all(|(step, byte)| self.text.at(self.at + step) == Some(byte.into()));
        if is_here {
            self.at += text.len();
        }
        is_here
    }

    fn string(&mut self) -> Option<Letters> {
        self.at += 1;
        let start = self.at;
        loop {
            match self.text.at(self.at)? {
                0x22 => {
                    self.at += 1;
                    return Some(self.text.part(start..self.at - 1));
                }
                0x5C => break,
                0..=0x1F => return None,
                _ => self.at += 1,
            }
        }
        let mut whole = Builder::default();
        whole.push_part(self.text, start..self.at);
        loop {
            let unit = self.text.at(self.at)?;
            self.at += 1;
            match unit {
                0x22 => return Some(whole.finish()),
                0..=0x1F => return None,
                0x5C => {
                    let unit = self.text.at(self.at)?;
                    self.at += 1;
                    whole.push_unit(match u8::try_from(unit).ok()? {
                        b'n' => 10,
                        b't' => 9,
                        b'r' => 13,
                        b'b' => 8,
                        b'f' => 12,
                        b'"' | b'\\' | b'/' => unit,
                        b'u' => {
                            let mut value = 0;
                            for _ in 0..4 {
                                let digit = self.text.at(self.at)?;
                                let digit = char::from_u32(digit.into())?.to_digit(16)?;
                                value = value * 16 + digit;
                                self.at += 1;
                            }
                            u16::try_from(value).ok()?
                        }
                        _ => return None,
                    });
                }
                _ => whole.push_unit(unit),
            }
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.at;
        let is_digit = |place| matches!(self.text.at(place), Some(0x30..=0x39));
        let mut at = self.at;
        if self.text.at(at) == Some(0x2D) {
            at += 1;
        }
        let digits = |mut place: usize| {
            let from = place;
            while is_digit(place) {
                place += 1;
            }
            (place > from).then_some(place)
        };
        at = if self.text.at(at) == Some(0x30) {
            at + 1
        } else {
            digits(at)?
        };
        if self.text.at(at) == Some(0x2E) {
            at = digits(at + 1)?;
        }
        if matches!(self.text.at(at), Some(0x45 | 0x65)) {
            let has_sign = matches!(self.text.at(at + 1), Some(0x2B | 0x2D));
            at = digits(at + 1 + usize::from(has_sign))?;
        }
        self.at = at;
        self.text.part(start..at).as_ascii()?.parse().ok()
    }
}

impl Engine {
    pub fn parse_json(&mut self, text: &Letters) -> Done<Value> {
        let mut reader = Reader {
            text,
            at: 0,
            depth: 0,
        };
        let value = self.json_value(&mut reader)?;
        if let Some(value) = value
            && reader.skip().is_none()
            && reader.at >= text.len()
        {
            return Ok(value);
        }
        let message = match text.at(reader.at) {
            None => String::from("Unexpected end of JSON input"),
            Some(unit) => {
                let letter = char::from_u32(unit.into()).unwrap_or('?');
                alloc::format!(
                    "Unexpected token '{letter}' in JSON at position {}",
                    reader.at
                )
            }
        };
        Err(self.mistake(Mistake::Syntax, &message))
    }

    fn json_value(&mut self, reader: &mut Reader) -> Done<Option<Value>> {
        self.count_step()?;
        let Some(first) = reader.skip() else {
            return Ok(None);
        };
        Ok(match first {
            b'"' => reader.string().map(|letters| self.heap.text(letters)),
            b'-' | b'0'..=b'9' => reader.number().map(Value::Number),
            b't' => reader.eat("true").then_some(Value::Bool(true)),
            b'f' => reader.eat("false").then_some(Value::Bool(false)),
            b'n' => reader.eat("null").then_some(Value::Null),
            b'[' | b'{' => {
                reader.depth += 1;
                if reader.depth > DEEPEST {
                    return Err(self.too_deep());
                }
                reader.at += 1;
                let value = if first == b'[' {
                    self.json_list(reader)?
                } else {
                    self.json_object(reader)?
                };
                reader.depth -= 1;
                value
            }
            _ => None,
        })
    }

    fn json_list(&mut self, reader: &mut Reader) -> Done<Option<Value>> {
        let mut values = Vec::new();
        if reader.skip() == Some(b']') {
            reader.at += 1;
            return Ok(Some(self.array(values)));
        }
        loop {
            let Some(value) = self.json_value(reader)? else {
                return Ok(None);
            };
            values.push(value);
            match reader.skip() {
                Some(b',') => reader.at += 1,
                Some(b']') => {
                    reader.at += 1;
                    return Ok(Some(self.array(values)));
                }
                _ => return Ok(None),
            }
        }
    }

    fn json_object(&mut self, reader: &mut Reader) -> Done<Option<Value>> {
        let object = self.new_object();
        if reader.skip() == Some(b'}') {
            reader.at += 1;
            return Ok(Some(Value::Object(object)));
        }
        loop {
            if reader.skip() != Some(b'"') {
                return Ok(None);
            }
            let Some(name) = reader.string() else {
                return Ok(None);
            };
            let name = self.heap.atoms.intern_letters(&name);
            if reader.skip() != Some(b':') {
                return Ok(None);
            }
            reader.at += 1;
            let Some(value) = self.json_value(reader)? else {
                return Ok(None);
            };
            self.define_value(object, name, value, Flags::ALL)?;
            match reader.skip() {
                Some(b',') => reader.at += 1,
                Some(b'}') => {
                    reader.at += 1;
                    return Ok(Some(Value::Object(object)));
                }
                _ => return Ok(None),
            }
        }
    }

    fn revive(&mut self, holder: ObjectRef, name: crate::atoms::Atom, work: Value) -> Done<Value> {
        let value = self.get(Value::Object(holder), name)?;
        if let Value::Object(object) = value {
            let keys = if self.is_array(value)? {
                let length = self.length_of(object)?;
                let length = numbers::to_u32(length);
                (0..length)
                    .filter_map(crate::atoms::Atom::of_index)
                    .collect()
            } else {
                self.listed_keys(object)?
            };
            for key in keys {
                let new = self.deeper(|engine| engine.revive(object, key, work))?;
                if new == Value::Undefined {
                    self.delete(object, key)?;
                } else {
                    self.define_value(object, key, new, Flags::ALL)?;
                }
                self.count_step()?;
            }
        }
        let name = self.heap.atom_text(name);
        self.call(work, Value::Object(holder), &[name, value])
    }

    fn is_raw(&self, value: Value) -> bool {
        match value {
            Value::Object(object) => matches!(self.heap.object(object).kind, Kind::Host(0, 0)),
            _ => false,
        }
    }

    pub fn json_text(&mut self, value: Value, by: Value, space: Value) -> Done<Value> {
        let mut writer = Writer {
            all: Builder::default(),
            by: Value::Undefined,
            only: None,
            gap: String::new(),
            indent: String::new(),
            open: Vec::new(),
        };
        if self.is_callable(by) {
            writer.by = by;
        } else if self.is_array(by)?
            && let Value::Object(list) = by
        {
            let length = self.length_of(list)?;
            let mut only = Vec::new();
            for value in self.all_items((list, length))? {
                let is_name = match value {
                    Value::Text(_) | Value::Number(_) => true,
                    Value::Object(object) => {
                        matches!(
                            self.heap.object(object).kind,
                            Kind::Text(_) | Kind::Number(_)
                        )
                    }
                    _ => false,
                };
                if is_name {
                    let text = self.to_text(value)?;
                    let name = self.heap.atom_of(text);
                    if !only.contains(&name) {
                        only.push(name);
                    }
                }
            }
            writer.only = Some(only);
        }
        let mut space = space;
        if let Value::Object(object) = space {
            match self.heap.object(object).kind {
                Kind::Number(_) => space = Value::Number(self.to_number(space)?),
                Kind::Text(_) => space = Value::Text(self.to_text(space)?),
                _ => {}
            }
        }
        writer.gap = match space {
            Value::Number(number) => {
                let count = numbers::to_whole(number).clamp(0.0, 10.0);
                " ".repeat(numbers::to_usize(count))
            }
            Value::Text(text) => self.plain_text(text).chars().take(10).collect(),
            _ => String::new(),
        };
        let holder = self.new_object();
        self.define_value(holder, names::EMPTY, value, Flags::ALL)?;
        if self.write_json(&mut writer, holder, names::EMPTY, value)? {
            return Ok(self.heap.text(writer.all.finish()));
        }
        Ok(Value::Undefined)
    }

    fn write_json(
        &mut self,
        writer: &mut Writer,
        holder: ObjectRef,
        name: crate::atoms::Atom,
        mut value: Value,
    ) -> Done<bool> {
        self.count_step()?;
        if matches!(value, Value::Object(_) | Value::Big(_)) {
            let method = self.get(value, names::TO_JSON)?;
            if self.is_callable(method) {
                let key = self.heap.atom_text(name);
                value = self.call(method, value, &[key])?;
            }
        }
        if writer.by != Value::Undefined {
            let key = self.heap.atom_text(name);
            value = self.call(writer.by, Value::Object(holder), &[key, value])?;
        }
        if let Value::Object(object) = value {
            match self.heap.object(object).kind {
                Kind::Number(_) => value = Value::Number(self.to_number(value)?),
                Kind::Text(_) => value = Value::Text(self.to_text(value)?),
                Kind::Bool(own) => value = Value::Bool(own),
                Kind::Big(own) => value = Value::Big(own),
                _ => {}
            }
        }
        match value {
            Value::Bool(true) => writer.all.push_str("true"),
            Value::Bool(false) => writer.all.push_str("false"),
            Value::Number(number) if number.is_finite() => {
                writer.all.push_str(&numbers::text_of(number));
            }
            Value::Null | Value::Number(_) => writer.all.push_str("null"),
            Value::Text(text) => {
                let letters = self.heap.letters(text);
                quote(&mut writer.all, &letters);
            }
            Value::Big(_) => return Err(self.wrong("Do not know how to serialize a BigInt")),
            Value::Object(object) if self.is_raw(value) => {
                let name = self.heap.atoms.intern("rawJSON");
                let text = self.own_data(object, name).unwrap_or_default();
                writer.all.push(&self.letters(text)?);
            }
            Value::Object(object) if !self.is_callable(value) => {
                if writer.open.contains(&object) {
                    return Err(self.wrong("Converting circular structure to JSON"));
                }
                writer.open.push(object);
                self.keep(&[value]);
                let is_list = self.is_array(value)?;
                self.deeper(|engine| engine.write_members(writer, object, is_list))?;
                writer.open.pop();
            }
            _ => return Ok(false),
        }
        if writer.all.len() > crate::heap::MOST_LETTERS || !self.heap.has_room(writer.all.len()) {
            return Err(self.out_of_range("Invalid string length"));
        }
        Ok(true)
    }

    fn write_members(&mut self, writer: &mut Writer, object: ObjectRef, is_list: bool) -> Done<()> {
        let before = writer.indent.len();
        let gap = writer.gap.clone();
        writer.indent += &gap;
        let (open, close) = if is_list { ("[", "]") } else { ("{", "}") };
        writer.all.push_str(open);
        let keys = if is_list {
            let length = self.length_of(object)?;
            let length = numbers::to_u32(length);
            (0..length)
                .filter_map(crate::atoms::Atom::of_index)
                .collect()
        } else {
            match &writer.only {
                Some(only) => only.clone(),
                None => self.listed_keys(object)?,
            }
        };
        let mut is_empty = true;
        for key in keys {
            let value = self.get(Value::Object(object), key)?;
            let start = writer.all.len();
            if !is_empty {
                writer.all.push_str(",");
            }
            if !writer.gap.is_empty() {
                writer.all.push_str("\n");
                writer.all.push_str(&writer.indent);
            }
            if !is_list {
                let name = self.heap.atoms.letters(key);
                quote(&mut writer.all, &name);
                writer
                    .all
                    .push_str(if writer.gap.is_empty() { ":" } else { ": " });
            }
            if self.write_json(writer, object, key, value)? {
                is_empty = false;
            } else if is_list {
                writer.all.push_str("null");
                is_empty = false;
            } else {
                writer.all.cut(start);
            }
        }
        writer.indent.truncate(before);
        if !is_empty && !writer.gap.is_empty() {
            writer.all.push_str("\n");
            writer.all.push_str(&writer.indent);
        }
        writer.all.push_str(close);
        Ok(())
    }
}

pub fn quote(all: &mut Builder, letters: &Letters) {
    all.push_str("\"");
    let mut start = 0;
    for (place, unit) in letters.units().enumerate() {
        let is_plain = matches!(unit, 0x20..=0x21 | 0x23..=0x5B | 0x5D..=0xD7FF | 0xE000..);
        if is_plain {
            continue;
        }
        let is_pair = letters
            .letter_at(place)
            .is_some_and(|(letter, _)| letter > 0xFFFF)
            || place > 0
                && (0xDC00..0xE000).contains(&unit)
                && letters
                    .letter_at(place - 1)
                    .is_some_and(|(letter, _)| letter > 0xFFFF);
        if is_pair {
            continue;
        }
        all.push_part(letters, start..place);
        start = place + 1;
        match unit {
            0x22 => all.push_str("\\\""),
            0x5C => all.push_str("\\\\"),
            8 => all.push_str("\\b"),
            9 => all.push_str("\\t"),
            10 => all.push_str("\\n"),
            12 => all.push_str("\\f"),
            13 => all.push_str("\\r"),
            _ => all.push_str(&alloc::format!("\\u{unit:04x}")),
        }
    }
    all.push_part(letters, start..letters.len());
    all.push_str("\"");
}
