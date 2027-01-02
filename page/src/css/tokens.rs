use alloc::borrow::Cow;
use alloc::string::String;

const UNKNOWN: char = '\u{FFFD}';
const DEEPEST: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Token<'a> {
    Word(Cow<'a, str>),
    Function(Cow<'a, str>),
    At(Cow<'a, str>),
    Hash(Cow<'a, str>, bool),
    Text(Cow<'a, str>),
    Address(Cow<'a, str>),
    Number(f32, bool),
    Percent(f32),
    Measure(f32, Cow<'a, str>),
    Mark(char),
    Open(char),
    Close(char),
    Space,
    Broken,
}

#[derive(Clone, Copy, Debug)]
pub struct Cursor<'a> {
    text: &'a str,
    at: usize,
}

const fn starts_name(letter: char) -> bool {
    letter.is_ascii_alphabetic() || letter == '_' || !letter.is_ascii() || letter == '\0'
}

const fn in_name(letter: char) -> bool {
    starts_name(letter) || letter.is_ascii_digit() || letter == '-'
}

const fn is_space(letter: char) -> bool {
    matches!(letter, ' ' | '\n' | '\t' | '\r' | '\u{C}')
}

const fn closing(open: char) -> char {
    match open {
        '{' => '}',
        '[' => ']',
        _ => ')',
    }
}

impl<'a> Cursor<'a> {
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self { text, at: 0 }
    }

    #[must_use]
    pub fn rest(&self) -> &'a str {
        self.text.get(self.at..).unwrap_or_default()
    }

    #[must_use]
    pub const fn place(&self) -> usize {
        self.at
    }

    #[must_use]
    pub fn since(&self, start: usize) -> &'a str {
        self.text.get(start..self.at).unwrap_or_default()
    }

    fn letter(&self, ahead: usize) -> Option<char> {
        let bytes = self.text.as_bytes();
        let byte = *bytes.get(self.at + ahead)?;
        if byte.is_ascii() {
            return Some(char::from(byte));
        }
        self.text.get(self.at + ahead..)?.chars().next()
    }

    fn starts_escape(&self, ahead: usize) -> bool {
        self.letter(ahead) == Some('\\')
            && self
                .letter(ahead + 1)
                .is_some_and(|next| !matches!(next, '\n' | '\r' | '\u{C}'))
    }

    fn starts_word(&self, ahead: usize) -> bool {
        match self.letter(ahead) {
            Some('-') => {
                self.letter(ahead + 1)
                    .is_some_and(|next| starts_name(next) || next == '-')
                    || self.starts_escape(ahead + 1)
            }
            Some(letter) => starts_name(letter) || self.starts_escape(ahead),
            None => false,
        }
    }

    fn starts_number(&self) -> bool {
        let is_digit =
            |ahead| matches!(self.letter(ahead), Some(letter) if letter.is_ascii_digit());
        let signed = usize::from(matches!(self.letter(0), Some('+' | '-')));
        is_digit(signed) || self.letter(signed) == Some('.') && is_digit(signed + 1)
    }

    fn escape(&mut self) -> char {
        self.at += 1;
        let digits = self
            .rest()
            .bytes()
            .take(6)
            .take_while(u8::is_ascii_hexdigit)
            .count();
        if digits == 0 {
            let Some(letter) = self.letter(0) else {
                return UNKNOWN;
            };
            self.at += letter.len_utf8();
            return letter;
        }
        let code = self.rest().get(..digits).unwrap_or_default();
        let code = u32::from_str_radix(code, 16).unwrap_or(0);
        self.at += digits;
        if self.rest().starts_with("\r\n") {
            self.at += 2;
        } else if self.letter(0).is_some_and(is_space) {
            self.at += 1;
        }
        char::from_u32(code)
            .filter(|letter| *letter != '\0')
            .unwrap_or(UNKNOWN)
    }

    fn name(&mut self) -> Cow<'a, str> {
        let rest = self.rest();
        let length = rest
            .find(|letter| !in_name(letter) || letter == '\0')
            .unwrap_or(rest.len());
        let plain = rest.get(..length).unwrap_or_default();
        self.at += length;
        if !self.starts_escape(0) && self.letter(0) != Some('\0') {
            return Cow::Borrowed(plain);
        }
        let mut name = String::from(plain);
        while let Some(letter) = self.letter(0) {
            if self.starts_escape(0) {
                name.push(self.escape());
            } else if in_name(letter) {
                name.push(if letter == '\0' { UNKNOWN } else { letter });
                self.at += letter.len_utf8();
            } else {
                break;
            }
        }
        Cow::Owned(name)
    }

    fn number(&mut self) -> Token<'a> {
        let start = self.at;
        let skip_digits = |cursor: &mut Self| {
            while cursor.letter(0).is_some_and(|next| next.is_ascii_digit()) {
                cursor.at += 1;
            }
        };
        if matches!(self.letter(0), Some('+' | '-')) {
            self.at += 1;
        }
        skip_digits(self);
        let mut is_whole = true;
        if self.letter(0) == Some('.') && self.letter(1).is_some_and(|next| next.is_ascii_digit()) {
            is_whole = false;
            self.at += 1;
            skip_digits(self);
        }
        if matches!(self.letter(0), Some('e' | 'E')) {
            let signed = usize::from(matches!(self.letter(1), Some('+' | '-')));
            if self
                .letter(1 + signed)
                .is_some_and(|next| next.is_ascii_digit())
            {
                is_whole = false;
                self.at += 1 + signed;
                skip_digits(self);
            }
        }
        let value: f32 = self.since(start).parse().unwrap_or(0.0);
        let value = value.clamp(f32::MIN, f32::MAX);
        if self.letter(0) == Some('%') {
            self.at += 1;
            return Token::Percent(value);
        }
        if self.starts_word(0) {
            return Token::Measure(value, self.name());
        }
        Token::Number(value, is_whole)
    }

    fn quoted(&mut self, quote: char) -> Token<'a> {
        self.at += 1;
        let rest = self.rest();
        let length = rest
            .find([quote, '\\', '\n', '\r', '\u{C}', '\0'])
            .unwrap_or(rest.len());
        let plain = rest.get(..length).unwrap_or_default();
        self.at += length;
        match self.letter(0) {
            None => return Token::Text(Cow::Borrowed(plain)),
            Some(letter) if letter == quote => {
                self.at += 1;
                return Token::Text(Cow::Borrowed(plain));
            }
            _ => {}
        }
        let mut text = String::from(plain);
        while let Some(letter) = self.letter(0) {
            match letter {
                _ if letter == quote => {
                    self.at += 1;
                    break;
                }
                '\n' | '\r' | '\u{C}' => return Token::Broken,
                '\\' if self.starts_escape(0) => text.push(self.escape()),
                '\\' => {
                    self.at += 1;
                    let broken = if self.rest().starts_with("\r\n") {
                        2
                    } else {
                        1
                    };
                    self.at = (self.at + broken).min(self.text.len());
                }
                _ => {
                    text.push(if letter == '\0' { UNKNOWN } else { letter });
                    self.at += letter.len_utf8();
                }
            }
        }
        Token::Text(Cow::Owned(text))
    }

    fn address(&mut self) -> Token<'a> {
        self.skip_spaces();
        let start = self.at;
        let mut address = String::new();
        let mut plain_end = None;
        while let Some(letter) = self.letter(0) {
            match letter {
                ')' => {
                    let end = *plain_end.get_or_insert(self.at);
                    self.at += 1;
                    return Token::Address(if address.is_empty() {
                        Cow::Borrowed(self.text.get(start..end).unwrap_or_default())
                    } else {
                        Cow::Owned(address)
                    });
                }
                _ if is_space(letter) => {
                    plain_end.get_or_insert(self.at);
                    self.skip_spaces();
                    if self.letter(0).is_some_and(|next| next != ')') {
                        return self.broken_address();
                    }
                }
                '"' | '\'' | '(' => return self.broken_address(),
                '\\' if !self.starts_escape(0) => return self.broken_address(),
                '\\' => {
                    if address.is_empty() {
                        address.push_str(self.since(start));
                    }
                    address.push(self.escape());
                }
                _ => {
                    if !address.is_empty() {
                        address.push(letter);
                    }
                    self.at += letter.len_utf8();
                }
            }
        }
        let end = plain_end.unwrap_or(self.at);
        Token::Address(if address.is_empty() {
            Cow::Borrowed(self.text.get(start..end).unwrap_or_default())
        } else {
            Cow::Owned(address)
        })
    }

    fn broken_address(&mut self) -> Token<'a> {
        while let Some(letter) = self.letter(0) {
            if self.starts_escape(0) {
                self.escape();
                continue;
            }
            self.at += letter.len_utf8();
            if letter == ')' {
                break;
            }
        }
        Token::Broken
    }

    fn skip_remarks(&mut self) -> bool {
        let start = self.at;
        while let Some(remark) = self.rest().strip_prefix("/*") {
            self.at += 2 + remark.find("*/").map_or(remark.len(), |end| end + 2);
        }
        self.at != start
    }

    pub fn skip_spaces(&mut self) {
        loop {
            let rest = self.rest();
            self.at += rest.len() - rest.trim_start_matches(is_space).len();
            if !self.skip_remarks() {
                return;
            }
        }
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        let mut ahead = *self;
        ahead.skip_spaces();
        ahead.rest().is_empty()
    }

    pub fn token(&mut self) -> Option<Token<'a>> {
        self.skip_remarks();
        let letter = self.letter(0)?;
        if is_space(letter) {
            self.skip_spaces();
            return Some(Token::Space);
        }
        if self.starts_number() {
            return Some(self.number());
        }
        if self.starts_word(0) {
            let name = self.name();
            if self.letter(0) != Some('(') {
                return Some(Token::Word(name));
            }
            self.at += 1;
            if name.eq_ignore_ascii_case("url") {
                let mut ahead = *self;
                ahead.skip_spaces();
                if !matches!(ahead.letter(0), Some('"' | '\'')) {
                    return Some(self.address());
                }
            }
            return Some(Token::Function(name));
        }
        match letter {
            '"' | '\'' => return Some(self.quoted(letter)),
            '#' if self.letter(1).is_some_and(in_name) || self.starts_escape(1) => {
                self.at += 1;
                let is_id = self.starts_word(0);
                return Some(Token::Hash(self.name(), is_id));
            }
            '@' if self.starts_word(1) => {
                self.at += 1;
                return Some(Token::At(self.name()));
            }
            _ => {}
        }
        for mark in ["<!--", "-->"] {
            if self.rest().starts_with(mark) {
                self.at += mark.len();
                return Some(Token::Space);
            }
        }
        self.at += letter.len_utf8();
        Some(match letter {
            '(' | '[' | '{' => Token::Open(letter),
            ')' | ']' | '}' => Token::Close(letter),
            _ => Token::Mark(letter),
        })
    }

    #[must_use]
    pub fn peek(&self) -> Option<Token<'a>> {
        let mut ahead = *self;
        ahead.skip_spaces();
        ahead.token()
    }

    pub fn solid(&mut self) -> Option<Token<'a>> {
        self.skip_spaces();
        self.token()
    }

    pub fn eat(&mut self, wanted: char) -> bool {
        let mut ahead = *self;
        let found = match ahead.solid() {
            Some(Token::Mark(letter) | Token::Open(letter) | Token::Close(letter)) => {
                letter == wanted
            }
            _ => false,
        };
        if found {
            *self = ahead;
        }
        found
    }

    pub fn word(&mut self) -> Option<Cow<'a, str>> {
        let mut ahead = *self;
        let Some(Token::Word(word)) = ahead.solid() else {
            return None;
        };
        *self = ahead;
        Some(word)
    }

    pub fn eat_word(&mut self, wanted: &str) -> bool {
        let mut ahead = *self;
        let found = ahead
            .word()
            .is_some_and(|word| word.eq_ignore_ascii_case(wanted));
        if found {
            *self = ahead;
        }
        found
    }

    pub fn attempt<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let before = *self;
        let found = read(self);
        if found.is_none() {
            *self = before;
        }
        found
    }

    #[must_use]
    pub fn inside(&mut self, open: char) -> Self {
        let start = self.at;
        let close = closing(open);
        let mut waiting = [' '; DEEPEST];
        let mut depth = 0;
        loop {
            let before = self.at;
            let Some(token) = self.token() else {
                return self.part(start, self.at);
            };
            match token {
                Token::Close(letter) if depth == 0 && letter == close => {
                    return self.part(start, before);
                }
                Token::Close(letter) if depth > 0 && letter == waiting[depth - 1] => depth -= 1,
                Token::Open(letter) if depth < DEEPEST => {
                    waiting[depth] = closing(letter);
                    depth += 1;
                }
                Token::Function(_) if depth < DEEPEST => {
                    waiting[depth] = ')';
                    depth += 1;
                }
                _ => {}
            }
        }
    }

    fn part(&self, start: usize, end: usize) -> Self {
        Self {
            text: self.text.get(..end).unwrap_or_default(),
            at: start,
        }
    }

    #[must_use]
    pub fn until(&mut self, stops: &[char]) -> Self {
        let start = self.at;
        loop {
            let before = self.at;
            match self.token() {
                None => return self.part(start, self.at),
                Some(Token::Open(letter)) if !stops.contains(&letter) => {
                    let _ = self.inside(letter);
                }
                Some(Token::Function(_)) => {
                    let _ = self.inside('(');
                }
                Some(Token::Mark(letter) | Token::Open(letter) | Token::Close(letter))
                    if stops.contains(&letter) =>
                {
                    self.at = before;
                    return self.part(start, before);
                }
                Some(_) => {}
            }
        }
    }

    pub fn by_commas(mut self) -> impl Iterator<Item = Self> {
        let mut is_done = false;
        core::iter::from_fn(move || {
            if is_done {
                return None;
            }
            let part = self.until(&[',']);
            is_done = !self.eat(',');
            Some(part)
        })
    }

    #[must_use]
    pub fn source(&self) -> &'a str {
        self.rest().trim_matches(is_space)
    }
}
