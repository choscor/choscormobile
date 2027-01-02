use crate::atoms::{Atom, Atoms};
use crate::letters::Builder;
use crate::numbers;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    End,
    Name(Atom),
    Word(Word),
    Private(Atom),
    Number(f64),
    Big(Atom),
    Text(Atom),
    Template { is_last: bool },
    Sign(Sign),
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: Kind,
    pub start: u32,
    pub end: u32,
    pub is_on_new_line: bool,
    pub has_escape: bool,
    pub is_old_octal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Problem {
    pub reason: &'static str,
    pub place: u32,
}

pub struct TemplatePart {
    pub cooked: Option<Atom>,
    pub raw: Atom,
}

macro_rules! words {
    ($($name:ident $text:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Word { $($name,)* }

        impl Word {
            const fn of(text: &[u8]) -> Option<Self> {
                match text {
                    $($text => Some(Self::$name),)*
                    _ => None,
                }
            }

            #[must_use]
            pub const fn text(self) -> &'static [u8] {
                match self {
                    $(Self::$name => $text,)*
                }
            }
        }
    };
}

words! {
    Break b"break",
    Case b"case",
    Catch b"catch",
    Class b"class",
    Const b"const",
    Continue b"continue",
    Debugger b"debugger",
    Default b"default",
    Delete b"delete",
    Do b"do",
    Else b"else",
    Enum b"enum",
    Export b"export",
    Extends b"extends",
    False b"false",
    Finally b"finally",
    For b"for",
    Function b"function",
    If b"if",
    Import b"import",
    In b"in",
    Instanceof b"instanceof",
    New b"new",
    Null b"null",
    Return b"return",
    Super b"super",
    Switch b"switch",
    This b"this",
    Throw b"throw",
    True b"true",
    Try b"try",
    Typeof b"typeof",
    Var b"var",
    Void b"void",
    While b"while",
    With b"with",
}

macro_rules! signs {
    ($($name:ident $text:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Sign { $($name,)* }

        const SIGNS: &[(&[u8], Sign)] = &[$(($text, Sign::$name),)*];
    };
}

signs! {
    ShiftRightPlainIs b">>>=",
    Spread b"...",
    Same b"===",
    NotSame b"!==",
    PowerIs b"**=",
    ShiftLeftIs b"<<=",
    ShiftRightIs b">>=",
    ShiftRightPlain b">>>",
    AndIs b"&&=",
    OrIs b"||=",
    OtherwiseIs b"??=",
    Arrow b"=>",
    Equal b"==",
    NotEqual b"!=",
    LessOrEqual b"<=",
    MoreOrEqual b">=",
    And b"&&",
    Or b"||",
    Otherwise b"??",
    Maybe b"?.",
    PlusPlus b"++",
    MinusMinus b"--",
    PlusIs b"+=",
    MinusIs b"-=",
    TimesIs b"*=",
    DivideIs b"/=",
    RestIs b"%=",
    BitAndIs b"&=",
    BitOrIs b"|=",
    BitXorIs b"^=",
    ShiftLeft b"<<",
    ShiftRight b">>",
    Power b"**",
    OpenBrace b"{",
    CloseBrace b"}",
    OpenParen b"(",
    CloseParen b")",
    OpenBracket b"[",
    CloseBracket b"]",
    Dot b".",
    Semicolon b";",
    Comma b",",
    Less b"<",
    More b">",
    Plus b"+",
    Minus b"-",
    Times b"*",
    Divide b"/",
    Rest b"%",
    BitAnd b"&",
    BitOr b"|",
    BitXor b"^",
    Not b"!",
    BitNot b"~",
    Question b"?",
    Colon b":",
    Is b"=",
    At b"@",
}

#[derive(Clone, Copy)]
pub struct Lexer<'a> {
    source: &'a str,
    place: usize,
    is_module: bool,
}

type Result<T> = core::result::Result<T, Problem>;

const fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

pub fn starts_name(letter: char) -> bool {
    letter.is_alphabetic() && letter != '\u{2E2F}'
        || matches!(letter, '$' | '_')
        || is_other_start(letter)
}

pub fn continues_name(letter: char) -> bool {
    starts_name(letter)
        || letter.is_numeric() && !matches!(letter, '²' | '³' | '¹' | '¼'..='¾')
        || matches!(
            letter,
            '\u{200C}' | '\u{200D}' | '\u{B7}' | '\u{387}' | '_' | '‿' | '⁀' | '\u{1369}'
                ..='\u{1371}' | '\u{19DA}' | '\u{30FB}' | '\u{FF65}'
        )
        || matches!(u32::from(letter), 0x300..=0x36F | 0x483..=0x487 | 0x591..=0x5BD | 0x610..=0x61A
            | 0x64B..=0x669 | 0x900..=0x903 | 0x93A..=0x94F | 0x1AB0..=0x1ABD | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20DC | 0x302A..=0x302F | 0x3099..=0x309A | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F | 0xE0100..=0xE01EF)
}

const fn is_other_start(letter: char) -> bool {
    matches!(letter, '℘' | '℮' | '゛' | '゜' | '\u{1885}' | '\u{1886}')
}

#[must_use]
pub const fn is_line_end(letter: char) -> bool {
    matches!(letter, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

#[must_use]
pub const fn is_space(letter: char) -> bool {
    matches!(
        letter,
        '\t' | '\u{B}' | '\u{C}' | ' ' | '\u{A0}' | '\u{FEFF}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

fn place_of(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}

impl<'a> Lexer<'a> {
    #[must_use]
    pub const fn new(source: &'a str, is_module: bool) -> Self {
        Self {
            source,
            place: 0,
            is_module,
        }
    }

    #[must_use]
    fn bytes(&self) -> &'a [u8] {
        &self.source.as_bytes()[self.place..]
    }

    fn byte(&self, ahead: usize) -> u8 {
        let bytes = self.source.as_bytes();
        bytes.get(self.place + ahead).copied().unwrap_or(0)
    }

    fn part(&self, range: impl core::slice::SliceIndex<str, Output = str>) -> &'a str {
        self.source.get(range).unwrap_or_default()
    }

    fn letter(&self) -> Option<char> {
        self.part(self.place..).chars().next()
    }

    fn problem<T>(&self, reason: &'static str) -> Result<T> {
        Err(Problem {
            reason,
            place: place_of(self.place),
        })
    }

    fn skip_line(&mut self) {
        let rest = self.part(self.place..);
        self.place += rest.find(is_line_end).unwrap_or(rest.len());
    }

    fn skip_space(&mut self) -> Result<bool> {
        let mut has_new_line = self.place == 0;
        loop {
            match self.byte(0) {
                b' ' | b'\t' | 0xB | 0xC => self.place += 1,
                b'\n' | b'\r' => {
                    has_new_line = true;
                    self.place += 1;
                }
                b'/' if self.byte(1) == b'/' => self.skip_line(),
                b'/' if self.byte(1) == b'*' => {
                    let rest = self.part(self.place + 2..);
                    let Some(end) = rest.find("*/") else {
                        return self.problem("a comment never ends");
                    };
                    has_new_line |= rest.get(..end).unwrap_or_default().contains(is_line_end);
                    self.place += end + 4;
                }
                b'#' if self.place == 0 && self.byte(1) == b'!' => self.skip_line(),
                b'<' if !self.is_module && self.bytes().starts_with(b"<!--") => self.skip_line(),
                b'-' if !self.is_module && has_new_line && self.bytes().starts_with(b"-->") => {
                    self.skip_line();
                }
                0x80.. => match self.letter() {
                    Some(letter) if is_line_end(letter) => {
                        has_new_line = true;
                        self.place += letter.len_utf8();
                    }
                    Some(letter) if is_space(letter) => self.place += letter.len_utf8(),
                    _ => return Ok(has_new_line),
                },
                _ => return Ok(has_new_line),
            }
        }
    }

    pub fn next(&mut self, atoms: &mut Atoms) -> Result<Token> {
        let is_on_new_line = self.skip_space()?;
        let start = place_of(self.place);
        let mut token = Token {
            kind: Kind::End,
            start,
            end: start,
            is_on_new_line,
            has_escape: false,
            is_old_octal: false,
        };
        token.kind = match self.byte(0) {
            0 if self.place >= self.source.len() => Kind::End,
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' | b'\\' | 0x80.. => {
                self.name(atoms, &mut token.has_escape)?
            }
            b'#' => {
                self.place += 1;
                let start = self.place;
                match self.name(atoms, &mut token.has_escape)? {
                    Kind::Name(name) => Kind::Private(name),
                    Kind::Word(_) => Kind::Private(atoms.intern(self.part(start..self.place))),
                    _ => return self.problem("a name is missing"),
                }
            }
            b'0'..=b'9' => self.number(atoms, &mut token)?,
            b'.' if self.byte(1).is_ascii_digit() => self.number(atoms, &mut token)?,
            quote @ (b'"' | b'\'') => self.text(atoms, quote, &mut token)?,
            b'`' => {
                self.place += 1;
                Kind::Template { is_last: false }
            }
            _ => self.sign()?,
        };
        token.end = place_of(self.place);
        Ok(token)
    }

    fn sign(&mut self) -> Result<Kind> {
        let bytes = self.bytes();
        let found = SIGNS.iter().find(|(text, _)| bytes.starts_with(text));
        let Some((text, sign)) = found else {
            return self.problem("an unknown letter");
        };
        if *sign == Sign::Maybe && self.byte(2).is_ascii_digit() {
            self.place += 1;
            return Ok(Kind::Sign(Sign::Question));
        }
        self.place += text.len();
        Ok(Kind::Sign(*sign))
    }

    fn name(&mut self, atoms: &mut Atoms, has_escape: &mut bool) -> Result<Kind> {
        let rest = self.bytes();
        let plain = rest.iter().position(|byte| !is_name_byte(*byte));
        let plain = plain.unwrap_or(rest.len());
        if rest
            .get(plain)
            .is_none_or(|next| *next < 0x80 && *next != b'\\')
        {
            if plain == 0 {
                return self.problem("a name is missing");
            }
            let text = self.part(self.place..self.place + plain);
            self.place += plain;
            return Ok(Word::of(text.as_bytes())
                .map_or_else(|| Kind::Name(atoms.intern(text)), Kind::Word));
        }
        let mut name = String::new();
        while let Some(mut letter) = self.letter() {
            let start = self.place;
            self.place += letter.len_utf8();
            if letter == '\\' {
                *has_escape = true;
                if self.byte(0) != b'u' {
                    return self.problem("a wrong letter in a name");
                }
                self.place += 1;
                let code = self.unicode_escape().and_then(char::from_u32);
                let Some(code) = code else {
                    return self.problem("a wrong letter in a name");
                };
                letter = code;
                if !continues_name(letter) || name.is_empty() && !starts_name(letter) {
                    return self.problem("a wrong letter in a name");
                }
            } else if !continues_name(letter) || name.is_empty() && !starts_name(letter) {
                self.place = start;
                break;
            }
            name.push(letter);
        }
        if name.is_empty() {
            return self.problem("an unknown letter");
        }
        Ok(Word::of(name.as_bytes()).map_or_else(|| Kind::Name(atoms.intern(&name)), Kind::Word))
    }

    fn unicode_escape(&mut self) -> Option<u32> {
        if self.byte(0) == b'{' {
            let rest = self.part(self.place + 1..);
            let end = rest.find('}')?;
            let digits = rest.get(..end)?;
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            let digits = digits.trim_start_matches('0');
            let value = if digits.is_empty() {
                0
            } else {
                u32::from_str_radix(digits, 16).ok()?
            };
            self.place += end + 2;
            return (value <= 0x0010_FFFF).then_some(value);
        }
        self.hex(4)
    }

    fn hex(&mut self, count: usize) -> Option<u32> {
        let digits = self.bytes().get(..count)?;
        if !digits.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let value = u32::from_str_radix(str::from_utf8(digits).ok()?, 16).ok()?;
        self.place += count;
        Some(value)
    }

    fn digits(&mut self, is_digit: fn(&u8) -> bool, into: &mut String) -> Result<()> {
        let mut was_digit = false;
        loop {
            let byte = self.byte(0);
            if is_digit(&byte) {
                into.push(byte.into());
                was_digit = true;
            } else if byte == b'_' && was_digit && is_digit(&self.byte(1)) {
                was_digit = false;
            } else if byte == b'_' {
                return self.problem("a wrong separator in a number");
            } else {
                return Ok(());
            }
            self.place += 1;
        }
    }

    fn number(&mut self, atoms: &mut Atoms, token: &mut Token) -> Result<Kind> {
        let radix = match (self.byte(0), self.byte(1)) {
            (b'0', b'x' | b'X') => 16,
            (b'0', b'o' | b'O') => 8,
            (b'0', b'b' | b'B') => 2,
            (b'0', b'0'..=b'9') => return self.old_number(token),
            (b'0', b'_') => return self.problem("a wrong separator in a number"),
            _ => 10,
        };
        let mut digits = String::new();
        if radix != 10 {
            self.place += 2;
            self.digits(u8::is_ascii_hexdigit, &mut digits)?;
            let is_right = |byte: u8| char::from(byte).is_digit(radix);
            if digits.is_empty() || !digits.bytes().all(is_right) {
                return self.problem("a wrong digit");
            }
            if self.byte(0) == b'n' {
                let prefix = match radix {
                    16 => "0x",
                    8 => "0o",
                    _ => "0b",
                };
                digits.insert_str(0, prefix);
                return self.big(atoms, &digits);
            }
            return self.after_number(Kind::Number(numbers::in_radix(digits.as_bytes(), radix)));
        }
        self.digits(u8::is_ascii_digit, &mut digits)?;
        if self.byte(0) == b'n' {
            return self.big(atoms, &digits);
        }
        if self.byte(0) == b'.' {
            self.place += 1;
            digits.push('.');
            if self.byte(0) == b'_' {
                return self.problem("a wrong separator in a number");
            }
            self.digits(u8::is_ascii_digit, &mut digits)?;
        }
        if matches!(self.byte(0), b'e' | b'E') {
            digits.push('e');
            self.place += 1;
            if matches!(self.byte(0), b'+' | b'-') {
                digits.push(self.byte(0).into());
                self.place += 1;
            }
            if !self.byte(0).is_ascii_digit() {
                return self.problem("a number has no exponent");
            }
            self.digits(u8::is_ascii_digit, &mut digits)?;
        }
        let Ok(value) = digits.parse() else {
            return self.problem("a wrong number");
        };
        self.after_number(Kind::Number(value))
    }

    fn big(&mut self, atoms: &mut Atoms, digits: &str) -> Result<Kind> {
        self.place += 1;
        let letters = crate::letters::Letters::of(&alloc::format!("{digits}n"));
        self.after_number(Kind::Big(atoms.intern_letters(&letters)))
    }

    fn old_number(&mut self, token: &mut Token) -> Result<Kind> {
        token.is_old_octal = true;
        let bytes = self.bytes();
        let count = bytes.iter().position(|byte| !byte.is_ascii_digit());
        let digits = &bytes[..count.unwrap_or(bytes.len())];
        if digits.iter().all(|digit| *digit < b'8') {
            self.place += digits.len();
            return self.after_number(Kind::Number(numbers::in_radix(digits, 8)));
        }
        let mut text: String = digits.iter().map(|digit| char::from(*digit)).collect();
        self.place += digits.len();
        if self.byte(0) == b'.' {
            text.push('.');
            self.place += 1;
            self.digits(u8::is_ascii_digit, &mut text)?;
        }
        let value = text.parse().unwrap_or(f64::NAN);
        self.after_number(Kind::Number(value))
    }

    fn after_number(&self, kind: Kind) -> Result<Kind> {
        if self
            .letter()
            .is_some_and(|letter| starts_name(letter) || letter.is_ascii_digit() || letter == '\\')
        {
            return self.problem("a letter follows a number");
        }
        Ok(kind)
    }

    fn text(&mut self, atoms: &mut Atoms, quote: u8, token: &mut Token) -> Result<Kind> {
        self.place += 1;
        let rest = self.bytes();
        let plain = rest
            .iter()
            .position(|byte| matches!(byte, b'\\' | b'\n' | b'\r') || *byte == quote);
        if let Some(plain) = plain
            && rest[plain] == quote
        {
            let text = self.part(self.place..self.place + plain);
            self.place += plain + 1;
            return Ok(Kind::Text(atoms.intern(text)));
        }
        let mut text = Builder::default();
        loop {
            let Some(letter) = self.letter() else {
                return self.problem("a text never ends");
            };
            self.place += letter.len_utf8();
            match letter {
                '\\' => {
                    token.has_escape = true;
                    let is_old = self.byte(0).is_ascii_digit()
                        && (self.byte(0) != b'0' || self.byte(1).is_ascii_digit());
                    token.is_old_octal |= is_old;
                    if !self.escape(&mut text, true) {
                        return self.problem("a wrong escape in a text");
                    }
                }
                '\n' | '\r' => return self.problem("a text never ends"),
                letter if u32::from(letter) == u32::from(quote) => break,
                letter => text.push_letter(letter.into()),
            }
        }
        Ok(Kind::Text(atoms.intern_letters(&text.finish())))
    }

    fn escape(&mut self, text: &mut Builder, allows_octal: bool) -> bool {
        let Some(letter) = self.letter() else {
            return false;
        };
        self.place += letter.len_utf8();
        let value = match letter {
            'n' => 0xA,
            't' => 0x9,
            'r' => 0xD,
            'b' => 0x8,
            'v' => 0xB,
            'f' => 0xC,
            '\r' => {
                if self.byte(0) == b'\n' {
                    self.place += 1;
                }
                return true;
            }
            '\n' | '\u{2028}' | '\u{2029}' => return true,
            'x' => match self.hex(2) {
                Some(value) => value,
                None => return false,
            },
            'u' => match self.unicode_escape() {
                Some(value) => value,
                None => return false,
            },
            '0' if !self.byte(0).is_ascii_digit() => 0,
            '0'..='9' if !allows_octal => return false,
            '0'..='7' => {
                let mut value = u32::from(letter) - 0x30;
                let most = if value < 4 { 2 } else { 1 };
                for _ in 0..most {
                    let next = self.byte(0);
                    if !(b'0'..=b'7').contains(&next) {
                        break;
                    }
                    value = value * 8 + u32::from(next - b'0');
                    self.place += 1;
                }
                value
            }
            letter => letter.into(),
        };
        text.push_letter(value);
        true
    }

    pub fn template_part(&mut self, atoms: &mut Atoms) -> Result<(TemplatePart, bool)> {
        let mut cooked = Some(Builder::default());
        let mut raw = Builder::default();
        loop {
            let Some(letter) = self.letter() else {
                return self.problem("a template never ends");
            };
            let start = self.place;
            self.place += letter.len_utf8();
            let is_last = match letter {
                '`' => true,
                '$' if self.byte(0) == b'{' => {
                    self.place += 1;
                    false
                }
                '\\' => {
                    let mut ignored = Builder::default();
                    let text = cooked.as_mut().unwrap_or(&mut ignored);
                    if !self.escape(text, false) {
                        cooked = None;
                    }
                    let source = self.part(start..self.place);
                    raw.push_str(&source.replace("\r\n", "\n").replace('\r', "\n"));
                    continue;
                }
                '\r' => {
                    if self.byte(0) == b'\n' {
                        self.place += 1;
                    }
                    raw.push_letter(0xA);
                    if let Some(text) = &mut cooked {
                        text.push_letter(0xA);
                    }
                    continue;
                }
                letter => {
                    raw.push_letter(letter.into());
                    if let Some(text) = &mut cooked {
                        text.push_letter(letter.into());
                    }
                    continue;
                }
            };
            let part = TemplatePart {
                cooked: cooked.map(|text| atoms.intern_letters(&text.finish())),
                raw: atoms.intern_letters(&raw.finish()),
            };
            return Ok((part, is_last));
        }
    }

    pub fn pattern(&mut self, atoms: &mut Atoms, start: u32) -> Result<(Atom, Atom)> {
        self.place = start as usize + 1;
        let mut is_in_set = false;
        loop {
            let Some(letter) = self.letter().filter(|letter| !is_line_end(*letter)) else {
                return self.problem("a pattern never ends");
            };
            self.place += letter.len_utf8();
            match letter {
                '\\' => match self.letter() {
                    Some(next) if !is_line_end(next) => self.place += next.len_utf8(),
                    _ => return self.problem("a pattern never ends"),
                },
                '[' => is_in_set = true,
                ']' => is_in_set = false,
                '/' if !is_in_set => break,
                _ => {}
            }
        }
        let body = atoms.intern(self.part(start as usize + 1..self.place - 1));
        let flags_start = self.place;
        while self.letter().is_some_and(continues_name) {
            self.place += self.letter().map_or(0, char::len_utf8);
        }
        let flags = self.part(flags_start..self.place);
        let seen: Vec<char> = flags.chars().collect();
        let is_right = seen
            .iter()
            .enumerate()
            .all(|(place, flag)| "dgimsuvy".contains(*flag) && !seen[..place].contains(flag));
        if !is_right || flags.contains('u') && flags.contains('v') {
            return self.problem("a pattern has a wrong flag");
        }
        Ok((body, atoms.intern(flags)))
    }
}
