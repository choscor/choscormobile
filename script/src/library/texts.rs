use super::{class, method};
use crate::atoms::Atom;
use crate::heap::{TextRef, Value};
use crate::letters::{Builder, Letters};
use crate::names;
use crate::numbers;
use crate::object::{Kind, Walk};
use crate::run::{Call, Done, Engine, Known, Native};
use alloc::string::String;
use alloc::vec::Vec;

static STRING: Native = class("String", 1, |engine, call| {
    let value = engine.argument(call, 0);
    let text = match value {
        _ if call.count == 0 => engine.heap.str(""),
        Value::Symbol(symbol) if call.new_target.is_none() => {
            let name = engine.heap.atoms.letters(symbol).text();
            engine.heap.str(&alloc::format!("Symbol({name})"))
        }
        _ => Value::Text(engine.to_text(value)?),
    };
    let (Some(new_target), Value::Text(text)) = (call.new_target, text) else {
        return Ok(text);
    };
    let prototype = engine.prototype_of(new_target, Known::Text)?;
    let object = engine.heap.plain(Some(prototype), Kind::Text(text));
    Ok(Value::Object(object))
});

static STATICS: &[Native] = &[
    method("fromCharCode", 1, |engine, call| {
        let mut text = Builder::default();
        for value in engine.arguments(call, 0) {
            let unit = numbers::to_u32(engine.to_number(value)?);
            text.push_unit(u16::try_from(unit & 0xFFFF).unwrap_or(0));
        }
        Ok(engine.heap.text(text.finish()))
    }),
    method("fromCodePoint", 1, |engine, call| {
        let mut text = Builder::default();
        for value in engine.arguments(call, 0) {
            let number = engine.to_number(value)?;
            let letter = numbers::to_index(number).filter(|letter| *letter <= 0x10_FFFF);
            let Some(letter) = letter else {
                let number = numbers::text_of(number);
                return Err(engine.out_of_range(&alloc::format!("Invalid code point {number}")));
            };
            text.push_letter(letter);
        }
        Ok(engine.heap.text(text.finish()))
    }),
    method("raw", 1, |engine, call| {
        let cooked = engine.argument(call, 0);
        let cooked = Value::Object(engine.to_object(cooked)?);
        let raw = engine.get(cooked, names::RAW)?;
        let raw = engine.to_object(raw)?;
        let length = numbers::to_usize(engine.length_of(raw)?);
        let mut text = Builder::default();
        for place in 0..length {
            let part = engine.at(raw, numbers::from_usize(place))?;
            text.push(&engine.letters(part)?);
            if place + 1 < length && place + 1 < call.count {
                let value = engine.argument(call, place + 1);
                text.push(&engine.letters(value)?);
            }
            engine.count_step()?;
        }
        Ok(engine.heap.text(text.finish()))
    }),
];

static METHODS: &[Native] = &[
    method("at", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let place = engine.argument(call, 0);
        let mut place = engine.to_whole(place)?;
        if place < 0.0 {
            place += numbers::from_usize(text.len());
        }
        let unit = Engine::unit_in(&text, place);
        Ok(unit.map_or(Value::Undefined, |unit| engine.heap.unit(unit)))
    }),
    method("charAt", 1, |engine, call| {
        let (text, place) = engine.text_and_place(call)?;
        let unit = Engine::unit_in(&text, place);
        Ok(match unit {
            Some(unit) => engine.heap.unit(unit),
            None => engine.heap.str(""),
        })
    }),
    method("charCodeAt", 1, |engine, call| {
        let (text, place) = engine.text_and_place(call)?;
        let unit = Engine::unit_in(&text, place);
        Ok(Value::Number(unit.map_or(f64::NAN, f64::from)))
    }),
    method("codePointAt", 1, |engine, call| {
        let (text, place) = engine.text_and_place(call)?;
        if Engine::unit_in(&text, place).is_none() {
            return Ok(Value::Undefined);
        }
        let letter = text.letter_at(numbers::to_usize(place));
        Ok(letter.map_or(Value::Undefined, |(letter, _)| Value::Number(letter.into())))
    }),
    method("concat", 1, |engine, call| {
        let mut text = Builder::default();
        text.push(&engine.this_text(call)?);
        for value in engine.arguments(call, 0) {
            text.push(&engine.letters(value)?);
        }
        Ok(engine.heap.text(text.finish()))
    }),
    method("endsWith", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let sought = engine.plain_sought(call)?;
        let length = numbers::from_usize(text.len());
        let end = engine.argument(call, 1);
        let end = if end == Value::Undefined {
            text.len()
        } else {
            numbers::to_usize(engine.to_whole(end)?.clamp(0.0, length))
        };
        let start = end.checked_sub(sought.len());
        Ok(Value::Bool(
            start.is_some_and(|start| text.has_at(&sought, start)),
        ))
    }),
    method("includes", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let sought = engine.plain_sought(call)?;
        let start = engine.clamped(call, 1, text.len())?;
        Ok(Value::Bool(text.find(&sought, start).is_some()))
    }),
    method("indexOf", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let sought = engine.argument(call, 0);
        let sought = engine.letters(sought)?;
        let start = engine.clamped(call, 1, text.len())?;
        Ok(place_value(text.find(&sought, start)))
    }),
    method("isWellFormed", 0, |engine, call| {
        let text = engine.this_text(call)?;
        let is_whole = char::decode_utf16(text.units()).all(|letter| letter.is_ok());
        Ok(Value::Bool(is_whole))
    }),
    method("lastIndexOf", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let sought = engine.argument(call, 0);
        let sought = engine.letters(sought)?;
        let most = engine.argument(call, 1);
        let most = engine.to_number(most)?;
        let most = if most.is_nan() {
            usize::MAX
        } else {
            numbers::to_usize(numbers::to_whole(most).max(0.0))
        };
        Ok(place_value(text.find_last(&sought, most)))
    }),
    method("localeCompare", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let other = engine.argument(call, 0);
        let other = engine.letters(other)?;
        let order = super::global::compare_words(&text, &other);
        Ok(Value::Number(f64::from(order as i8)))
    }),
    method("match", 1, |engine, call| {
        engine.by_pattern(call, names::MATCH, None)
    }),
    method("matchAll", 1, |engine, call| {
        let pattern = engine.argument(call, 0);
        if engine.is_pattern(pattern)? {
            let flags = engine.get(pattern, names::FLAGS)?;
            if flags.is_nothing() || engine.letters(flags)?.find(&Letters::of("g"), 0).is_none() {
                return Err(engine.wrong("matchAll must be called with a global RegExp"));
            }
        }
        engine.by_pattern(call, names::MATCH_ALL, Some("g"))
    }),
    method("normalize", 0, |engine, call| {
        let text = engine.this_text(call)?;
        let form = match engine.argument(call, 0) {
            Value::Undefined => Letters::of("NFC"),
            form => engine.letters(form)?,
        };
        let form = form.text();
        if !matches!(&*form, "NFC" | "NFD" | "NFKC" | "NFKD") {
            let text = "The normalization form should be one of NFC, NFD, NFKC, NFKD";
            return Err(engine.out_of_range(text));
        }
        if text.as_ascii().is_some() {
            return Ok(engine.heap.text(text));
        }
        let text = super::global::normalized(&text, form.ends_with('D'));
        Ok(engine.heap.text(text))
    }),
    method("padEnd", 1, |engine, call| engine.padded(call, false)),
    method("padStart", 1, |engine, call| engine.padded(call, true)),
    method("repeat", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let count = engine.argument(call, 0);
        let count = engine.to_whole(count)?;
        if count < 0.0 || count.is_infinite() {
            return Err(engine.out_of_range("Invalid count value"));
        }
        let length = numbers::from_usize(text.len()) * count;
        engine.check_length(length)?;
        if text.is_empty() {
            return Ok(engine.heap.str(""));
        }
        let mut whole = Builder::default();
        for _ in 0..numbers::to_usize(count) {
            whole.push(&text);
        }
        Ok(engine.heap.text(whole.finish()))
    }),
    method("replace", 2, |engine, call| {
        engine.replaced_text(call, names::REPLACE, false)
    }),
    method("replaceAll", 2, |engine, call| {
        let pattern = engine.argument(call, 0);
        if engine.is_pattern(pattern)? {
            let flags = engine.get(pattern, names::FLAGS)?;
            if flags.is_nothing() || engine.letters(flags)?.find(&Letters::of("g"), 0).is_none() {
                return Err(engine.wrong("replaceAll must be called with a global RegExp"));
            }
        }
        engine.replaced_text(call, names::REPLACE, true)
    }),
    method("search", 1, |engine, call| {
        engine.by_pattern(call, names::SEARCH, None)
    }),
    method("slice", 2, |engine, call| {
        let text = engine.this_text(call)?;
        let length = numbers::from_usize(text.len());
        let (start, end) = (engine.argument(call, 0), engine.argument(call, 1));
        let start = engine.place_in(start, length, 0.0)?;
        let end = engine.place_in(end, length, length)?;
        Ok(engine.text_part(&text, start, end))
    }),
    method("split", 2, |engine, call| {
        if call.this.is_nothing() {
            return Err(engine.wrong("String.prototype.split called on null or undefined"));
        }
        let (between, limit) = (engine.argument(call, 0), engine.argument(call, 1));
        if let Value::Object(_) = between
            && let Some(method) = engine.method_of(between, names::SPLIT)?
        {
            return engine.call(method, between, &[call.this, limit]);
        }
        let text = engine.letters(call.this)?;
        let limit = match limit {
            Value::Undefined => u32::MAX,
            limit => numbers::to_u32(engine.to_number(limit)?),
        } as usize;
        let sought = engine.letters(between)?;
        if limit == 0 {
            return Ok(engine.array(Vec::new()));
        }
        if between == Value::Undefined {
            let text = engine.heap.text(text);
            return Ok(engine.array(Vec::from([text])));
        }
        let mut parts = Vec::new();
        if sought.is_empty() {
            for unit in text.units().take(limit) {
                parts.push(engine.heap.unit(unit));
            }
            return Ok(engine.array(parts));
        }
        let mut start = 0;
        while let Some(place) = text.find(&sought, start) {
            parts.push(engine.heap.text(text.part(start..place)));
            start = place + sought.len();
            if parts.len() >= limit {
                return Ok(engine.array(parts));
            }
        }
        parts.push(engine.heap.text(text.part(start..text.len())));
        Ok(engine.array(parts))
    }),
    method("startsWith", 1, |engine, call| {
        let text = engine.this_text(call)?;
        let sought = engine.plain_sought(call)?;
        let start = engine.clamped(call, 1, text.len())?;
        Ok(Value::Bool(text.has_at(&sought, start)))
    }),
    method("substr", 2, |engine, call| {
        let text = engine.this_text(call)?;
        let length = numbers::from_usize(text.len());
        let start = engine.argument(call, 0);
        let start = engine.place_in(start, length, 0.0)?;
        let count = match engine.argument(call, 1) {
            Value::Undefined => length,
            count => engine.to_whole(count)?,
        };
        let end = (start + count).clamp(0.0, length);
        Ok(engine.text_part(&text, start, end))
    }),
    method("substring", 2, |engine, call| {
        let text = engine.this_text(call)?;
        let length = numbers::from_usize(text.len());
        let start = engine.argument(call, 0);
        let start = engine.to_whole(start)?.clamp(0.0, length);
        let end = match engine.argument(call, 1) {
            Value::Undefined => length,
            end => engine.to_whole(end)?.clamp(0.0, length),
        };
        Ok(engine.text_part(&text, start.min(end), start.max(end)))
    }),
    method("toLocaleLowerCase", 0, |engine, call| {
        engine.in_case(call, false)
    }),
    method("toLocaleUpperCase", 0, |engine, call| {
        engine.in_case(call, true)
    }),
    method("toLowerCase", 0, |engine, call| engine.in_case(call, false)),
    method("toUpperCase", 0, |engine, call| engine.in_case(call, true)),
    method("toString", 0, |engine, call| engine.own_text(call.this)),
    method("valueOf", 0, |engine, call| engine.own_text(call.this)),
    method("toWellFormed", 0, |engine, call| {
        let text = engine.this_text(call)?;
        Ok(engine.heap.str(&text.text()))
    }),
    method("trim", 0, |engine, call| engine.trimmed(call, true, true)),
    method("trimEnd", 0, |engine, call| {
        engine.trimmed(call, false, true)
    }),
    method("trimStart", 0, |engine, call| {
        engine.trimmed(call, true, false)
    }),
    method("[Symbol.iterator]", 0, |engine, call| {
        let text = engine.this_text(call)?;
        let text = engine.heap.text_ref(text);
        Ok(engine.walk(Known::TextIterator, Walk::Text { text, place: 0 }))
    }),
    method("anchor", 1, |e, c| e.in_tag(c, "a", "name")),
    method("big", 0, |e, c| e.in_tag(c, "big", "")),
    method("blink", 0, |e, c| e.in_tag(c, "blink", "")),
    method("bold", 0, |e, c| e.in_tag(c, "b", "")),
    method("fixed", 0, |e, c| e.in_tag(c, "tt", "")),
    method("fontcolor", 1, |e, c| e.in_tag(c, "font", "color")),
    method("fontsize", 1, |e, c| e.in_tag(c, "font", "size")),
    method("italics", 0, |e, c| e.in_tag(c, "i", "")),
    method("link", 1, |e, c| e.in_tag(c, "a", "href")),
    method("small", 0, |e, c| e.in_tag(c, "small", "")),
    method("strike", 0, |e, c| e.in_tag(c, "strike", "")),
    method("sub", 0, |e, c| e.in_tag(c, "sub", "")),
    method("sup", 0, |e, c| e.in_tag(c, "sup", "")),
];

fn place_value(place: Option<usize>) -> Value {
    Value::Number(place.map_or(-1.0, numbers::from_usize))
}

pub fn prepare(engine: &mut Engine) {
    let parent = engine.known(Known::Object);
    let empty = engine.heap.text_ref(Letters::of(""));
    let prototype = engine.heap.plain(Some(parent), Kind::Text(empty));
    engine.set_known(Known::Text, prototype);
    let class = engine.add_class(&STRING, prototype, STATICS, METHODS);
    for (name, other) in [("trimLeft", "trimStart"), ("trimRight", "trimEnd")] {
        let other = engine.heap.atoms.intern(other);
        if let Some(value) = engine.own_data(prototype, other) {
            engine.add_value(prototype, name, value, crate::shape::Flags::HIDDEN);
        }
    }
    engine.add_global("String", Value::Object(class));
}

fn is_space(unit: u16) -> bool {
    char::from_u32(unit.into())
        .is_some_and(|letter| crate::lexer::is_space(letter) || crate::lexer::is_line_end(letter))
}

pub fn trim(text: &Letters, at_start: bool, at_end: bool) -> Letters {
    let (mut start, mut end) = (0, text.len());
    while at_start && start < end && text.at(start).is_some_and(is_space) {
        start += 1;
    }
    while at_end && end > start && text.at(end - 1).is_some_and(is_space) {
        end -= 1;
    }
    text.part(start..end)
}

impl Engine {
    fn this_text(&mut self, call: &Call) -> Done<Letters> {
        if call.this.is_nothing() {
            return Err(self.wrong("String method called on null or undefined"));
        }
        self.letters(call.this)
    }

    fn own_text(&mut self, value: Value) -> Done<Value> {
        match value {
            Value::Text(_) => return Ok(value),
            Value::Object(object) => {
                if let Kind::Text(text) = self.heap.object(object).kind {
                    return Ok(Value::Text(text));
                }
            }
            _ => {}
        }
        Err(self.wrong("This is not a string"))
    }

    fn unit_in(text: &Letters, place: f64) -> Option<u16> {
        if place < 0.0 || place >= numbers::from_usize(text.len()) {
            return None;
        }
        text.at(numbers::to_usize(place))
    }

    fn text_and_place(&mut self, call: &Call) -> Done<(Letters, f64)> {
        let text = self.this_text(call)?;
        let place = self.argument(call, 0);
        Ok((text, self.to_whole(place)?))
    }

    fn clamped(&mut self, call: &Call, place: usize, length: usize) -> Done<usize> {
        let value = self.argument(call, place);
        let whole = self.to_whole(value)?;
        Ok(numbers::to_usize(
            whole.clamp(0.0, numbers::from_usize(length)),
        ))
    }

    pub fn text_part(&mut self, text: &Letters, start: f64, end: f64) -> Value {
        if start >= end {
            return self.heap.str("");
        }
        let range = numbers::to_usize(start)..numbers::to_usize(end);
        self.heap.text(text.part(range))
    }

    pub fn is_pattern(&mut self, value: Value) -> Done<bool> {
        let Value::Object(object) = value else {
            return Ok(false);
        };
        let matcher = self.get(value, names::MATCH)?;
        if matcher != Value::Undefined {
            return Ok(self.is_true(matcher));
        }
        Ok(matches!(self.heap.object(object).kind, Kind::Pattern(_)))
    }

    fn plain_sought(&mut self, call: &Call) -> Done<Letters> {
        let sought = self.argument(call, 0);
        if self.is_pattern(sought)? {
            return Err(self.wrong("First argument must not be a regular expression"));
        }
        self.letters(sought)
    }

    pub fn check_length(&mut self, length: f64) -> Done<()> {
        let most = numbers::from_usize(crate::heap::MOST_LETTERS);
        if length > most || !self.heap.has_room(numbers::to_usize(length)) {
            return Err(self.out_of_range("Invalid string length"));
        }
        Ok(())
    }

    fn padded(&mut self, call: &Call, at_start: bool) -> Done<Value> {
        let text = self.this_text(call)?;
        let wanted = self.argument(call, 0);
        let wanted = self.to_length(wanted)?;
        let filler = match self.argument(call, 1) {
            Value::Undefined => Letters::of(" "),
            filler => self.letters(filler)?,
        };
        if wanted <= numbers::from_usize(text.len()) || filler.is_empty() {
            return Ok(self.heap.text(text));
        }
        self.check_length(wanted)?;
        let count = numbers::to_usize(wanted) - text.len();
        let mut whole = Builder::default();
        if !at_start {
            whole.push(&text);
        }
        let mut left = count;
        while left > 0 {
            let size = left.min(filler.len());
            whole.push_part(&filler, 0..size);
            left -= size;
        }
        if at_start {
            whole.push(&text);
        }
        Ok(self.heap.text(whole.finish()))
    }

    fn trimmed(&mut self, call: &Call, at_start: bool, at_end: bool) -> Done<Value> {
        let text = self.this_text(call)?;
        Ok(self.heap.text(trim(&text, at_start, at_end)))
    }

    fn in_case(&mut self, call: &Call, is_upper: bool) -> Done<Value> {
        let text = self.this_text(call)?;
        if let Some(ascii) = text.as_ascii() {
            let changed = if is_upper {
                ascii.to_ascii_uppercase()
            } else {
                ascii.to_ascii_lowercase()
            };
            return Ok(self.heap.str(&changed));
        }
        let mut whole = Builder::default();
        let mut run = String::new();
        let finish = |run: &mut String, whole: &mut Builder| {
            let changed = if is_upper {
                run.to_uppercase()
            } else {
                run.to_lowercase()
            };
            whole.push_str(&changed);
            run.clear();
        };
        for letter in char::decode_utf16(text.units()) {
            match letter {
                Ok(letter) => run.push(letter),
                Err(half) => {
                    finish(&mut run, &mut whole);
                    whole.push_unit(half.unpaired_surrogate());
                }
            }
        }
        finish(&mut run, &mut whole);
        Ok(self.heap.text(whole.finish()))
    }

    fn in_tag(&mut self, call: &Call, tag: &str, field: &str) -> Done<Value> {
        let text = self.this_text(call)?;
        let mut whole = Builder::default();
        whole.push_str("<");
        whole.push_str(tag);
        if !field.is_empty() {
            let value = self.argument(call, 0);
            let value = self.letters(value)?;
            whole.push_str(&alloc::format!(" {field}=\""));
            for unit in value.units() {
                if unit == 0x22 {
                    whole.push_str("&quot;");
                } else {
                    whole.push_unit(unit);
                }
            }
            whole.push_str("\"");
        }
        whole.push_str(">");
        whole.push(&text);
        whole.push_str(&alloc::format!("</{tag}>"));
        Ok(self.heap.text(whole.finish()))
    }

    fn by_pattern(&mut self, call: &Call, name: Atom, flags: Option<&str>) -> Done<Value> {
        if call.this.is_nothing() {
            return Err(self.wrong("String method called on null or undefined"));
        }
        let pattern = self.argument(call, 0);
        if let Value::Object(_) = pattern
            && let Some(method) = self.method_of(pattern, name)?
        {
            return self.call(method, pattern, &[call.this]);
        }
        let text = Value::Text(self.to_text(call.this)?);
        let flags = self.heap.str(flags.unwrap_or(""));
        let pattern = self.new_pattern(pattern, flags)?;
        let method = self.get(pattern, name)?;
        self.call(method, pattern, &[text])
    }

    fn replaced_text(&mut self, call: &Call, name: Atom, is_all: bool) -> Done<Value> {
        if call.this.is_nothing() {
            return Err(self.wrong("String.prototype.replace called on null or undefined"));
        }
        let (sought, mut by) = (self.argument(call, 0), self.argument(call, 1));
        if let Value::Object(_) = sought
            && let Some(method) = self.method_of(sought, name)?
        {
            return self.call(method, sought, &[call.this, by]);
        }
        let own = self.to_text(call.this)?;
        let text = self.heap.letters(own);
        let sought = self.to_text(sought)?;
        let letters = self.heap.letters(sought);
        let is_work = self.is_callable(by);
        if !is_work {
            by = Value::Text(self.to_text(by)?);
        }
        let mut whole = Builder::default();
        let mut after = 0;
        let mut next = text.find(&letters, 0);
        while let Some(place) = next {
            whole.push_part(&text, after..place);
            let found = Value::Text(sought);
            if is_work {
                let number = Value::Number(numbers::from_usize(place));
                let values = [found, number, Value::Text(own)];
                let value = self.call(by, Value::Undefined, &values)?;
                whole.push(&self.letters(value)?);
            } else {
                let by = self.letters(by)?;
                let matched = (&letters, place);
                self.expand(&mut whole, &by, &text, matched, &[], Value::Undefined)?;
            }
            after = place + letters.len();
            self.check_length(numbers::from_usize(whole.len()))?;
            self.count_step()?;
            if !is_all {
                break;
            }
            next = text.find(&letters, place + letters.len().max(1));
        }
        whole.push_part(&text, after..text.len());
        Ok(self.heap.text(whole.finish()))
    }

    pub fn expand(
        &mut self,
        whole: &mut Builder,
        by: &Letters,
        text: &Letters,
        (matched, start): (&Letters, usize),
        groups: &[Value],
        names: Value,
    ) -> Done<()> {
        let mut place = 0;
        let digit = |place: usize| {
            let unit = by.at(place)?;
            char::from_u32(unit.into())?.to_digit(10)
        };
        while let Some(unit) = by.at(place) {
            let next = by.at(place + 1).and_then(|unit| u8::try_from(unit).ok());
            if unit != u16::from(b'$') {
                whole.push_unit(unit);
                place += 1;
                continue;
            }
            place += 2;
            match next {
                Some(b'$') => whole.push_str("$"),
                Some(b'&') => whole.push(matched),
                Some(b'`') => whole.push_part(text, 0..start),
                Some(b'\'') => {
                    let end = (start + matched.len()).min(text.len());
                    whole.push_part(text, end..text.len());
                }
                Some(b'0'..=b'9') => {
                    let first = digit(place - 1).unwrap_or(0) as usize;
                    let both = digit(place).map(|second| first * 10 + second as usize);
                    let is_group = |group: &usize| (1..=groups.len()).contains(group);
                    let group = match both.filter(is_group) {
                        Some(group) => {
                            place += 1;
                            Some(group)
                        }
                        None => Some(first).filter(is_group),
                    };
                    match group {
                        Some(group) if groups[group - 1] != Value::Undefined => {
                            whole.push(&self.letters(groups[group - 1])?);
                        }
                        Some(_) => {}
                        None => {
                            whole.push_str("$");
                            place -= 1;
                        }
                    }
                }
                Some(b'<') if names != Value::Undefined => {
                    let Some(end) = by.find(&Letters::of(">"), place) else {
                        whole.push_str("$<");
                        continue;
                    };
                    let name = self.heap.atoms.intern_letters(&by.part(place..end));
                    let value = self.get(names, name)?;
                    if value != Value::Undefined {
                        whole.push(&self.letters(value)?);
                    }
                    place = end + 1;
                }
                _ => {
                    whole.push_str("$");
                    place -= 1;
                }
            }
        }
        Ok(())
    }

    pub fn plain_text(&mut self, text: TextRef) -> String {
        self.heap.letters(text).text()
    }
}
