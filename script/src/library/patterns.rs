use super::{class, method};
use crate::heap::{ObjectRef, TextRef, Value};
use crate::letters::{Builder, Letters};
use crate::names;
use crate::numbers;
use crate::object::{Kind, Pattern, Walk};
use crate::pattern::Program;
use crate::run::{Call, Done, Engine, Known, Mistake, Native, Stop, Thrown};
use crate::shape::Flags;
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

static REGEXP: Native = class("RegExp", 2, |engine, call| {
    let (pattern, flags) = (engine.argument(call, 0), engine.argument(call, 1));
    let is_pattern = engine.is_pattern(pattern)?;
    if call.new_target.is_none() && is_pattern && flags == Value::Undefined {
        let class = engine.get(pattern, names::CONSTRUCTOR)?;
        if class == Value::Object(call.function) {
            return Ok(pattern);
        }
    }
    let class = call.new_target.unwrap_or(call.function);
    let own = match pattern {
        Value::Object(object) => match &engine.heap.object(object).kind {
            Kind::Pattern(pattern) => Some((pattern.source, pattern.flags)),
            _ => None,
        },
        _ => None,
    };
    let (source, old_flags) = if let Some((source, old)) = own {
        (engine.heap.atom_text(source), engine.heap.atom_text(old))
    } else if is_pattern {
        let source = engine.get(pattern, names::SOURCE)?;
        let old = if flags == Value::Undefined {
            engine.get(pattern, names::FLAGS)?
        } else {
            flags
        };
        (source, old)
    } else {
        (pattern, Value::Undefined)
    };
    let prototype = engine.prototype_of(class, Known::Pattern)?;
    let flags = if flags == Value::Undefined {
        old_flags
    } else {
        flags
    };
    engine.pattern_with(source, flags, prototype)
});

static STATICS: &[Native] = &[method("escape", 1, |engine, call| {
    let Value::Text(text) = engine.argument(call, 0) else {
        return Err(engine.wrong("RegExp.escape requires a string"));
    };
    let text = engine.heap.letters(text);
    Ok(engine.heap.text(escaped(&text)))
})];

macro_rules! flag {
    ($name:literal, $letter:literal) => {
        method($name, 0, |engine, call| engine.has_flag(call, $letter))
    };
}

static METHODS: &[Native] = &[
    method("compile", 2, |engine, call| {
        let object = engine.this_pattern(call.this)?;
        let (source, flags) = (engine.argument(call, 0), engine.argument(call, 1));
        let fresh = engine.new_pattern(source, flags)?;
        if let Value::Object(fresh) = fresh {
            let kind = core::mem::take(&mut engine.heap.object_mut(fresh).kind);
            engine.heap.object_mut(object).kind = kind;
            engine.set(call.this, names::LAST_INDEX, Value::Number(0.0))?;
        }
        Ok(call.this)
    }),
    method("exec", 1, |engine, call| {
        let object = engine.this_pattern(call.this)?;
        let text = engine.argument(call, 0);
        let text = engine.to_text(text)?;
        engine.match_once(object, text)
    }),
    method("test", 1, |engine, call| {
        let own = engine.object_argument(call.this)?;
        let text = engine.argument(call, 0);
        let text = engine.to_text(text)?;
        Ok(Value::Bool(engine.match_by(own, text)? != Value::Null))
    }),
    method("toString", 0, |engine, call| {
        engine.object_argument(call.this)?;
        let source = engine.get(call.this, names::SOURCE)?;
        let source = engine.letters(source)?;
        let flags = engine.get(call.this, names::FLAGS)?;
        let flags = engine.letters(flags)?;
        let mut text = Builder::default();
        text.push_str("/");
        text.push(&source);
        text.push_str("/");
        text.push(&flags);
        Ok(engine.heap.text(text.finish()))
    }),
    method("get flags", 0, |engine, call| {
        engine.object_argument(call.this)?;
        let mut text = Builder::default();
        for (name, letter) in [
            ("hasIndices", "d"),
            ("global", "g"),
            ("ignoreCase", "i"),
            ("multiline", "m"),
            ("dotAll", "s"),
            ("unicode", "u"),
            ("unicodeSets", "v"),
            ("sticky", "y"),
        ] {
            let name = engine.heap.atoms.intern(name);
            let value = engine.get(call.this, name)?;
            if engine.is_true(value) {
                text.push_str(letter);
            }
        }
        Ok(engine.heap.text(text.finish()))
    }),
    method("get source", 0, |engine, call| {
        if call.this == Value::Object(engine.known(Known::Pattern)) {
            return Ok(engine.heap.str("(?:)"));
        }
        let object = engine.this_pattern(call.this)?;
        let source = match &engine.heap.object(object).kind {
            Kind::Pattern(pattern) => pattern.source,
            _ => names::EMPTY,
        };
        let source = engine.heap.atoms.letters(source);
        Ok(engine.heap.text(printed(&source)))
    }),
    flag!("get hasIndices", 'd'),
    flag!("get global", 'g'),
    flag!("get ignoreCase", 'i'),
    flag!("get multiline", 'm'),
    flag!("get dotAll", 's'),
    flag!("get unicode", 'u'),
    flag!("get unicodeSets", 'v'),
    flag!("get sticky", 'y'),
    method("[Symbol.match]", 1, |engine, call| {
        let own = engine.object_argument(call.this)?;
        let text = engine.argument(call, 0);
        let text = engine.to_text(text)?;
        let flags = engine.flags_of(call.this)?;
        if !flags.contains('g') {
            return engine.match_by(own, text);
        }
        let is_unicode = flags.contains(['u', 'v']);
        engine.set(call.this, names::LAST_INDEX, Value::Number(0.0))?;
        let mut all = Vec::new();
        loop {
            let found = engine.match_by(own, text)?;
            if found == Value::Null {
                break;
            }
            let whole = engine.item(found, Value::Number(0.0))?;
            let whole = engine.to_text(whole)?;
            if engine.heap.length(whole) == 0 {
                engine.step_past(call.this, text, is_unicode)?;
            }
            all.push(Value::Text(whole));
            engine.count_step()?;
        }
        Ok(if all.is_empty() {
            Value::Null
        } else {
            engine.array(all)
        })
    }),
    method("[Symbol.matchAll]", 1, |engine, call| {
        let own = engine.object_argument(call.this)?;
        let text = engine.argument(call, 0);
        let text = engine.to_text(text)?;
        let class = engine.pattern_species(own)?;
        let flags = engine.flags_of(call.this)?;
        let flag_text = engine.heap.str(&flags);
        let pattern = engine.make(class, &[call.this, flag_text])?;
        let last = engine.get(call.this, names::LAST_INDEX)?;
        let last = engine.to_length(last)?;
        engine.set(pattern, names::LAST_INDEX, Value::Number(last))?;
        let pattern = engine.object_argument(pattern)?;
        let walk = Walk::Matches {
            pattern,
            text,
            is_global: flags.contains('g'),
            is_unicode: flags.contains(['u', 'v']),
            is_done: false,
        };
        Ok(engine.walk(Known::PatternIterator, walk))
    }),
    method("[Symbol.replace]", 2, |engine, call| {
        engine.replace_matches(call)
    }),
    method("[Symbol.search]", 1, |engine, call| {
        let own = engine.object_argument(call.this)?;
        let text = engine.argument(call, 0);
        let text = engine.to_text(text)?;
        let before = engine.get(call.this, names::LAST_INDEX)?;
        if !engine.is_same_value(before, Value::Number(0.0)) {
            engine.set(call.this, names::LAST_INDEX, Value::Number(0.0))?;
        }
        let found = engine.match_by(own, text)?;
        let after = engine.get(call.this, names::LAST_INDEX)?;
        if !engine.is_same_value(after, before) {
            engine.set(call.this, names::LAST_INDEX, before)?;
        }
        if found == Value::Null {
            return Ok(Value::Number(-1.0));
        }
        engine.get(found, names::INDEX)
    }),
    method("[Symbol.split]", 2, Engine::split_by),
];

static STEPS: &[Native] = &[method("next", 0, |engine, call| {
    let (pattern, text, is_global, is_unicode, is_done) =
        engine.walk_state(call.this, |walk| match walk {
            Walk::Matches {
                pattern,
                text,
                is_global,
                is_unicode,
                is_done,
            } => {
                let all = (*pattern, *text, *is_global, *is_unicode, *is_done);
                *is_done |= !*is_global;
                Some(all)
            }
            _ => None,
        })?;
    if is_done {
        return Ok(engine.step_result(None));
    }
    let found = engine.match_by(pattern, text)?;
    if found == Value::Null {
        engine.walk_state(call.this, |walk| {
            if let Walk::Matches { is_done, .. } = walk {
                *is_done = true;
            }
            Some(())
        })?;
        return Ok(engine.step_result(None));
    }
    if is_global {
        let whole = engine.item(found, Value::Number(0.0))?;
        let whole = engine.to_text(whole)?;
        if engine.heap.length(whole) == 0 {
            engine.step_past(Value::Object(pattern), text, is_unicode)?;
        }
    }
    Ok(engine.step_result(Some(found)))
})];

pub fn prepare(engine: &mut Engine) {
    let class = engine.add_global_class(&REGEXP, Known::Pattern, STATICS, METHODS);
    engine.add_species(class);
    engine.set_known(Known::PatternClass, class);
    let prototype = engine.known(Known::Pattern);
    if let Some(Value::Object(exec)) = engine.own_data(prototype, names::EXEC) {
        engine.set_known(Known::PatternExec, exec);
    }
    let prototype = engine.fresh_prototype(Known::PatternIterator, Known::Iterator);
    engine.add_methods(prototype, STEPS);
    engine.add_tag(prototype, "RegExp String Iterator");
}

fn printed(source: &Letters) -> Letters {
    if source.is_empty() {
        return Letters::of("(?:)");
    }
    let mut text = Builder::default();
    let (mut is_escaped, mut is_in_class) = (false, false);
    for unit in source.units() {
        let letter = char::from_u32(unit.into()).unwrap_or(' ');
        let line = match letter {
            '\n' => "n",
            '\r' => "r",
            '\u{2028}' => "u2028",
            '\u{2029}' => "u2029",
            _ => "",
        };
        if !line.is_empty() {
            if !is_escaped {
                text.push_str("\\");
            }
            text.push_str(line);
            is_escaped = false;
            continue;
        }
        if letter == '/' && !is_escaped && !is_in_class {
            text.push_str("\\");
        }
        match letter {
            '[' if !is_escaped => is_in_class = true,
            ']' if !is_escaped => is_in_class = false,
            _ => {}
        }
        is_escaped = letter == '\\' && !is_escaped;
        text.push_unit(unit);
    }
    text.finish()
}

fn escaped(source: &Letters) -> Letters {
    let mut text = Builder::default();
    let mut place = 0;
    while let Some((letter, size)) = source.letter_at(place) {
        let plain = char::from_u32(letter);
        let is_word = plain.is_some_and(|letter| letter.is_ascii_alphanumeric());
        match plain {
            _ if is_word && place == 0 => text.push_str(&alloc::format!("\\x{letter:02x}")),
            Some(sign) if "^$\\.*+?()[]{}|/".contains(sign) => {
                text.push_str("\\");
                text.push_letter(letter);
            }
            Some('\t') => text.push_str("\\t"),
            Some('\n') => text.push_str("\\n"),
            Some('\u{B}') => text.push_str("\\v"),
            Some('\u{C}') => text.push_str("\\f"),
            Some('\r') => text.push_str("\\r"),
            Some(sign)
                if ",-=<>#&!%:;@~'`\"".contains(sign)
                    || crate::lexer::is_space(sign)
                    || crate::lexer::is_line_end(sign) =>
            {
                let escape = if letter < 256 {
                    alloc::format!("\\x{letter:02x}")
                } else {
                    alloc::format!("\\u{letter:04x}")
                };
                text.push_str(&escape);
            }
            None => text.push_str(&alloc::format!("\\u{letter:04x}")),
            _ => text.push_letter(letter),
        }
        place += size;
    }
    text.finish()
}

impl Engine {
    fn this_pattern(&mut self, value: Value) -> Done<ObjectRef> {
        if let Value::Object(object) = value
            && let Kind::Pattern(_) = self.heap.object(object).kind
        {
            return Ok(object);
        }
        Err(self.wrong("This is not a regular expression"))
    }

    fn has_flag(&mut self, call: &Call, letter: char) -> Done<Value> {
        if call.this == Value::Object(self.known(Known::Pattern)) {
            return Ok(Value::Undefined);
        }
        let object = self.this_pattern(call.this)?;
        Ok(Value::Bool(self.own_flags(object).contains(letter)))
    }

    fn own_flags(&self, object: ObjectRef) -> alloc::string::String {
        match &self.heap.object(object).kind {
            Kind::Pattern(pattern) => self.heap.atoms.letters(pattern.flags).text(),
            _ => alloc::string::String::new(),
        }
    }

    fn flags_of(&mut self, value: Value) -> Done<alloc::string::String> {
        let flags = self.get(value, names::FLAGS)?;
        Ok(self.letters(flags)?.text())
    }

    pub fn new_pattern(&mut self, source: Value, flags: Value) -> Done<Value> {
        let prototype = self.known(Known::Pattern);
        self.pattern_with(source, flags, prototype)
    }

    fn pattern_with(&mut self, source: Value, flags: Value, prototype: ObjectRef) -> Done<Value> {
        let mut texts = [names::EMPTY; 2];
        for (slot, value) in texts.iter_mut().zip([source, flags]) {
            if value != Value::Undefined {
                let text = self.to_text(value)?;
                *slot = self.heap.atom_of(text);
            }
        }
        self.pattern_from(texts[0], texts[1], prototype)
    }

    pub fn pattern_from(
        &mut self,
        source: crate::atoms::Atom,
        flags: crate::atoms::Atom,
        prototype: ObjectRef,
    ) -> Done<Value> {
        let program = if let Some(program) = self.programs.get(&(source, flags)) {
            program.clone()
        } else {
            let atoms = &self.heap.atoms;
            let (body, letters) = (atoms.letters(source), atoms.letters(flags));
            match Program::new(&body, &letters) {
                Ok(program) => {
                    let program = Rc::new(program);
                    self.programs.insert((source, flags), program.clone());
                    program
                }
                Err(problem) => {
                    let text = alloc::format!(
                        "Invalid regular expression: /{}/{}: {problem}",
                        body.text(),
                        letters.text()
                    );
                    return Err(self.mistake(Mistake::Syntax, &text));
                }
            }
        };
        let pattern = Pattern {
            program,
            source,
            flags,
        };
        let object = self
            .heap
            .plain(Some(prototype), Kind::Pattern(Box::new(pattern)));
        let last = Value::Number(0.0);
        self.heap
            .add_slot(object, names::LAST_INDEX, last, Flags::WRITABLE);
        Ok(Value::Object(object))
    }

    fn match_by(&mut self, pattern: ObjectRef, text: TextRef) -> Done<Value> {
        let own = Value::Object(pattern);
        let exec = self.get(own, names::EXEC)?;
        let is_plain = exec == Value::Object(self.known(Known::PatternExec));
        if !is_plain && self.is_callable(exec) {
            let result = self.call(exec, own, &[Value::Text(text)])?;
            if !matches!(result, Value::Object(_) | Value::Null) {
                return Err(self.wrong("exec must return an object or null"));
            }
            return Ok(result);
        }
        let pattern = self.this_pattern(own)?;
        self.match_once(pattern, text)
    }

    fn match_once(&mut self, object: ObjectRef, text: TextRef) -> Done<Value> {
        let own = Value::Object(object);
        let last = self.get(own, names::LAST_INDEX)?;
        let last = self.to_length(last)?;
        let flags = self.own_flags(object);
        let is_sticky = flags.contains('y');
        let moves = is_sticky || flags.contains('g');
        let start = if moves { last } else { 0.0 };
        let letters = self.heap.letters(text);
        let Kind::Pattern(pattern) = &self.heap.object(object).kind else {
            return Ok(Value::Null);
        };
        let program = pattern.program.clone();
        let spans = if start > numbers::from_usize(letters.len()) {
            None
        } else {
            let mut start = numbers::to_usize(start);
            let is_middle = start > 0
                && flags.contains(['u', 'v'])
                && letters
                    .letter_at(start - 1)
                    .is_some_and(|(_, size)| size == 2);
            start -= usize::from(is_middle);
            match program.run(&letters, start, is_sticky, self.steps_mut()) {
                Ok(spans) => spans,
                Err(_) => return Err(Thrown::Stop(Stop::TooSlow)),
            }
        };
        let Some(spans) = spans else {
            if moves {
                self.set(own, names::LAST_INDEX, Value::Number(0.0))?;
            }
            return Ok(Value::Null);
        };
        let (from, to) = spans[0].unwrap_or((0, 0));
        if moves {
            let to = Value::Number(numbers::from_usize(to));
            self.set(own, names::LAST_INDEX, to)?;
        }
        let mut values = Vec::with_capacity(spans.len());
        for span in &spans {
            values.push(match span {
                Some((start, end)) => self.heap.text(letters.part(*start..*end)),
                None => Value::Undefined,
            });
        }
        let groups = self.named(&program, &values);
        let result = self.array(values);
        let index = Value::Number(numbers::from_usize(from));
        if let Value::Object(array) = result {
            for (name, value) in [
                (names::INDEX, index),
                (names::INPUT, Value::Text(text)),
                (names::GROUPS, groups),
            ] {
                self.heap.add_slot(array, name, value, Flags::ALL);
            }
            if flags.contains('d') {
                let mut pairs = Vec::with_capacity(spans.len());
                for span in spans {
                    pairs.push(match span {
                        Some((start, end)) => {
                            let ends = [start, end];
                            let ends = ends.map(|end| Value::Number(numbers::from_usize(end)));
                            self.array(ends.to_vec())
                        }
                        None => Value::Undefined,
                    });
                }
                let groups = self.named(&program, &pairs);
                let pairs = self.array(pairs);
                if let Value::Object(pairs) = pairs {
                    self.heap.add_slot(pairs, names::GROUPS, groups, Flags::ALL);
                }
                self.heap.add_slot(array, names::INDICES, pairs, Flags::ALL);
            }
        }
        Ok(result)
    }

    fn named(&mut self, program: &Program, values: &[Value]) -> Value {
        if program.names.is_empty() {
            return Value::Undefined;
        }
        let groups = self.heap.plain(None, Kind::Plain);
        for (name, group) in &program.names {
            let name = self.heap.atoms.intern_letters(name);
            let value = values[*group as usize];
            let old = self.own_data(groups, name);
            if old.is_none() {
                self.heap.add_slot(groups, name, value, Flags::ALL);
            } else if value != Value::Undefined {
                self.define_value(groups, name, value, Flags::ALL).ok();
            }
        }
        Value::Object(groups)
    }

    fn step_past(&mut self, pattern: Value, text: TextRef, is_unicode: bool) -> Done<()> {
        let last = self.get(pattern, names::LAST_INDEX)?;
        let last = self.to_length(last)?;
        let next = self.place_after(text, last, is_unicode);
        self.set(pattern, names::LAST_INDEX, Value::Number(next))
    }

    fn place_after(&mut self, text: TextRef, place: f64, is_unicode: bool) -> f64 {
        if is_unicode
            && place < numbers::from_usize(self.heap.length(text))
            && let Some((_, size)) = self.heap.letters(text).letter_at(numbers::to_usize(place))
        {
            return place + numbers::from_usize(size);
        }
        place + 1.0
    }

    fn pattern_species(&mut self, own: ObjectRef) -> Done<Value> {
        let class = Value::Object(self.known(Known::PatternClass));
        self.species(own, class)
    }

    fn replace_matches(&mut self, call: &Call) -> Done<Value> {
        let own = self.object_argument(call.this)?;
        let (text, mut by) = (self.argument(call, 0), self.argument(call, 1));
        let text = self.to_text(text)?;
        let is_work = self.is_callable(by);
        if !is_work {
            by = Value::Text(self.to_text(by)?);
        }
        let flags = self.flags_of(call.this)?;
        let is_global = flags.contains('g');
        let is_unicode = flags.contains(['u', 'v']);
        if is_global {
            self.set(call.this, names::LAST_INDEX, Value::Number(0.0))?;
        }
        let mut all = Vec::new();
        loop {
            let found = self.match_by(own, text)?;
            if found == Value::Null {
                break;
            }
            self.keep(&[found]);
            all.push(found);
            if !is_global {
                break;
            }
            let whole = self.item(found, Value::Number(0.0))?;
            let whole = self.to_text(whole)?;
            if self.heap.length(whole) == 0 {
                self.step_past(call.this, text, is_unicode)?;
            }
            self.count_step()?;
        }
        let letters = self.heap.letters(text);
        let length = numbers::from_usize(letters.len());
        let mut whole = Builder::default();
        let mut after = 0;
        for found in all {
            let result = self.object_argument(found)?;
            let count = self.length_of(result)?.max(1.0);
            let matched = self.at(result, 0.0)?;
            let matched = self.to_text(matched)?;
            let place = self.get(found, names::INDEX)?;
            let place = self.to_whole(place)?.clamp(0.0, length);
            let mut groups = Vec::new();
            for group in 1..numbers::to_usize(count) {
                self.count_step()?;
                let value = self.at(result, numbers::from_usize(group))?;
                groups.push(if value == Value::Undefined {
                    value
                } else {
                    Value::Text(self.to_text(value)?)
                });
            }
            let mut named = self.get(found, names::GROUPS)?;
            let start = numbers::to_usize(place);
            let size = self.heap.length(matched);
            let mut piece = Builder::default();
            if is_work {
                let mut values = Vec::from([Value::Text(matched)]);
                values.extend(groups);
                values.extend([Value::Number(place), Value::Text(text)]);
                if named != Value::Undefined {
                    values.push(named);
                }
                let value = self.call(by, Value::Undefined, &values)?;
                piece.push(&self.letters(value)?);
            } else {
                if named != Value::Undefined {
                    named = Value::Object(self.to_object(named)?);
                }
                let by = self.letters(by)?;
                let matched = (&self.heap.letters(matched), start);
                self.expand(&mut piece, &by, &letters, matched, &groups, named)?;
            }
            if start >= after {
                whole.push_part(&letters, after..start);
                whole.push(&piece.finish());
                after = start + size;
            }
            self.check_length(numbers::from_usize(whole.len()))?;
            self.count_step()?;
        }
        if after < letters.len() {
            whole.push_part(&letters, after..letters.len());
        }
        Ok(self.heap.text(whole.finish()))
    }

    fn split_by(&mut self, call: &Call) -> Done<Value> {
        let own = self.object_argument(call.this)?;
        let (text, limit) = (self.argument(call, 0), self.argument(call, 1));
        let text = self.to_text(text)?;
        let class = self.pattern_species(own)?;
        let mut flags = self.flags_of(call.this)?;
        let is_unicode = flags.contains(['u', 'v']);
        if !flags.contains('y') {
            flags.push('y');
        }
        let flags = self.heap.str(&flags);
        let splitter = self.make(class, &[call.this, flags])?;
        let limit = match limit {
            Value::Undefined => u32::MAX,
            limit => numbers::to_u32(self.to_number(limit)?),
        } as usize;
        let mut parts = Vec::new();
        if limit == 0 {
            return Ok(self.array(parts));
        }
        let pattern = self.object_argument(splitter)?;
        let letters = self.heap.letters(text);
        if letters.is_empty() {
            if self.match_by(pattern, text)? == Value::Null {
                parts.push(Value::Text(text));
            }
            return Ok(self.array(parts));
        }
        let length = numbers::from_usize(letters.len());
        let (mut after, mut place) = (0.0, 0.0);
        while place < length {
            self.count_step()?;
            self.set(splitter, names::LAST_INDEX, Value::Number(place))?;
            let found = self.match_by(pattern, text)?;
            let mut end = after;
            if found != Value::Null {
                let last = self.get(splitter, names::LAST_INDEX)?;
                end = self.to_length(last)?.min(length);
            }
            if found == Value::Null || end.to_bits() == after.to_bits() {
                place = self.place_after(text, place, is_unicode);
                continue;
            }
            parts.push(self.text_part(&letters, after, place));
            if parts.len() >= limit {
                return Ok(self.array(parts));
            }
            after = end;
            let result = self.object_argument(found)?;
            let count = numbers::to_usize(self.length_of(result)?);
            for group in 1..count {
                self.count_step()?;
                let value = self.at(result, numbers::from_usize(group))?;
                self.keep(&[value]);
                parts.push(value);
                if parts.len() >= limit {
                    return Ok(self.array(parts));
                }
            }
            place = after;
        }
        parts.push(self.text_part(&letters, after, length));
        Ok(self.array(parts))
    }
}
