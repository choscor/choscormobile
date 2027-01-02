use alloc::string::String;
use alloc::vec::Vec;

use super::entities;

const LONGEST_NAME: usize = 33;
const UNKNOWN: char = '\u{FFFD}';
const OLD_LETTERS: [u32; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Data,
    Plain,
    Raw,
    Script,
    Title,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub closes_itself: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doctype {
    pub name: Option<String>,
    pub public: Option<String>,
    pub system: Option<String>,
    pub is_broken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Doctype(Doctype),
    Start(Tag),
    End(Tag),
    Text(String),
    Comment(String),
    Instruction { target: String, data: String },
    Finished,
}

enum Found {
    Token(Token),
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Escape {
    None,
    Once,
    Twice,
}

pub struct Tokens {
    input: String,
    at: usize,
    written_end: Option<usize>,
    is_complete: bool,
    pub mode: Mode,
    pub allows_cdata: bool,
    pub last_start: String,
}

pub const fn is_space(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\u{C}' | '\r' | ' ')
}

fn known(text: &str) -> String {
    text.replace('\0', "\u{FFFD}")
}

impl Tokens {
    pub const fn new() -> Self {
        Self {
            input: String::new(),
            at: 0,
            written_end: None,
            is_complete: false,
            mode: Mode::Data,
            allows_cdata: false,
            last_start: String::new(),
        }
    }

    pub fn feed(&mut self, text: &str) {
        let mut text = text;
        if self.input.ends_with('\r') {
            self.input.pop();
            self.input.push('\n');
            text = text.strip_prefix('\n').unwrap_or(text);
        }
        push_lines(&mut self.input, text);
    }

    pub fn complete(&mut self) {
        if self.input.ends_with('\r') {
            self.input.pop();
            self.input.push('\n');
        }
        self.is_complete = true;
    }

    pub fn write(&mut self, text: &str) {
        let mut lines = String::new();
        push_lines(&mut lines, text);
        let lines = lines.replace('\r', "\n");
        let end = self.written_end.unwrap_or(self.at);
        self.input.insert_str(end, &lines);
        self.written_end = Some(end + lines.len());
    }

    pub const fn finish_writing(&mut self) {
        self.written_end = None;
    }

    pub const fn is_writing(&self) -> bool {
        self.written_end.is_some()
    }

    fn end(&self) -> usize {
        self.written_end.unwrap_or_else(|| {
            self.input.len() - usize::from(!self.is_complete && self.input.ends_with('\r'))
        })
    }

    const fn is_last(&self) -> bool {
        self.is_complete && self.written_end.is_none()
    }

    fn rest(&self) -> &str {
        self.input.get(self.at..self.end()).unwrap_or_default()
    }

    fn after(&self, count: usize) -> &str {
        self.rest().get(count..).unwrap_or_default()
    }

    pub fn advance(&mut self) -> Option<Token> {
        if self.at > 1 << 16 && self.at > self.input.len() / 2 && self.written_end.is_none() {
            self.input.drain(..self.at);
            self.at = 0;
        }
        loop {
            if self.rest().is_empty() {
                return self.is_last().then_some(Token::Finished);
            }
            let start = self.at;
            let found = match self.mode {
                Mode::Data => self.data(),
                Mode::Plain => {
                    let text = known(self.rest());
                    self.at = self.end();
                    Some(Found::Token(Token::Text(text)))
                }
                Mode::Title => self.title(),
                Mode::Raw => self.raw(),
                Mode::Script => self.script(),
            };
            match found {
                Some(Found::Token(token)) => return Some(token),
                Some(Found::Nothing) => {}
                None if self.is_last() => {
                    self.at = self.end();
                    return Some(Token::Finished);
                }
                None => {
                    self.at = start;
                    return None;
                }
            }
        }
    }

    fn data(&mut self) -> Option<Found> {
        let mut text = String::new();
        loop {
            let rest = self.rest();
            let plain = rest.find(['<', '&']).unwrap_or(rest.len());
            text.push_str(rest.get(..plain)?);
            self.at += plain;
            if self.rest().is_empty() {
                break;
            }
            if self.rest().starts_with('&') {
                let before = self.at;
                if self.reference(&mut text, false).is_none() {
                    self.at = before;
                    break;
                }
                continue;
            }
            let following = self.after(1).chars().next();
            let is_markup = following
                .is_some_and(|next| next.is_ascii_alphabetic() || matches!(next, '/' | '!' | '?'));
            if !is_markup {
                if following.is_none() && !self.is_last() {
                    break;
                }
                text.push('<');
                self.at += 1;
                continue;
            }
            if !text.is_empty() {
                break;
            }
            return self.markup(&mut text);
        }
        (!text.is_empty()).then_some(Found::Token(Token::Text(text)))
    }

    fn markup(&mut self, text: &mut String) -> Option<Found> {
        match self.after(1).chars().next()? {
            '/' => match self.after(2).chars().next() {
                None if self.is_last() => {
                    text.push_str("</");
                    self.at += 2;
                    Some(Found::Token(Token::Text(core::mem::take(text))))
                }
                None => None,
                Some('>') => {
                    self.at += 3;
                    Some(Found::Nothing)
                }
                Some(letter) if letter.is_ascii_alphabetic() => {
                    self.at += 2;
                    Some(Found::Token(Token::End(self.tag()?)))
                }
                Some(_) => self.odd_comment(2),
            },
            '!' => self.declaration(),
            '?' => self.instruction(),
            _ => {
                self.at += 1;
                let tag = self.tag()?;
                self.last_start.clone_from(&tag.name);
                Some(Found::Token(Token::Start(tag)))
            }
        }
    }

    fn odd_comment(&mut self, skipped: usize) -> Option<Found> {
        self.at += skipped;
        let rest = self.rest();
        let end = match rest.find('>') {
            None if !self.is_last() => return None,
            end => end,
        };
        let comment = known(rest.get(..end.unwrap_or(rest.len()))?);
        self.at += end.map_or(rest.len(), |end| end + 1);
        Some(Found::Token(Token::Comment(comment)))
    }

    fn could_start(&self, text: &str, wanted: &str) -> bool {
        !self.is_last()
            && text.len() < wanted.len()
            && wanted
                .get(..text.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(text))
    }

    fn declaration(&mut self) -> Option<Found> {
        const DOCTYPE: &str = "doctype";
        const CDATA: &str = "[CDATA[";
        let rest = self.after(2);
        if rest.starts_with("--") {
            self.at += 4;
            return self.comment();
        }
        if rest
            .get(..DOCTYPE.len())
            .is_some_and(|word| word.eq_ignore_ascii_case(DOCTYPE))
        {
            self.at += 2 + DOCTYPE.len();
            return self.doctype();
        }
        if rest.starts_with(CDATA) {
            if !self.allows_cdata {
                return self.odd_comment(2);
            }
            self.at += 2 + CDATA.len();
            let rest = self.rest();
            let end = match rest.find("]]>") {
                None if !self.is_last() => return None,
                end => end,
            };
            let text = String::from(rest.get(..end.unwrap_or(rest.len()))?);
            self.at += end.map_or(rest.len(), |end| end + 3);
            return Some(if text.is_empty() {
                Found::Nothing
            } else {
                Found::Token(Token::Text(text))
            });
        }
        let may_follow = ["--", DOCTYPE, CDATA];
        if may_follow
            .iter()
            .any(|wanted| self.could_start(rest, wanted))
        {
            return None;
        }
        self.odd_comment(2)
    }

    fn comment(&mut self) -> Option<Found> {
        let rest = self.rest();
        for short in [">", "->"] {
            if rest.starts_with(short) {
                self.at += short.len();
                return Some(Found::Token(Token::Comment(String::new())));
            }
        }
        let ends = ["-->", "--!>"].map(|end| rest.find(end).map(|at| (at, end.len())));
        let found = ends.into_iter().flatten().min();
        let (comment, used) = match found {
            Some((at, length)) => (rest.get(..at)?, at + length),
            None if !self.is_last() => return None,
            None => {
                let endings = ["--!", "--", "-"];
                let mut cut = endings.iter().filter_map(|end| rest.strip_suffix(end));
                (cut.next().unwrap_or(rest), rest.len())
            }
        };
        let comment = known(comment);
        self.at += used;
        Some(Found::Token(Token::Comment(comment)))
    }

    fn instruction(&mut self) -> Option<Found> {
        let rest = self.after(2);
        let is_name = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_');
        let length = rest.find(|letter| !is_name(letter)).unwrap_or(rest.len());
        let target = rest.get(..length)?;
        let after = rest.get(length..)?.chars().next()?;
        let starts = target
            .starts_with(|letter: char| letter.is_ascii_alphabetic() || letter == '_')
            && !target.eq_ignore_ascii_case("xml")
            && !target.eq_ignore_ascii_case("xml-stylesheet")
            && (is_space(after) || matches!(after, '>' | '?'));
        if !starts {
            return self.odd_comment(1);
        }
        let end = rest.find('>')?;
        let data = rest.get(length..end)?.trim_start_matches(is_space);
        let data = data.strip_suffix('?').unwrap_or(data);
        let token = Token::Instruction {
            target: target.into(),
            data: known(data),
        };
        self.at += 2 + end + 1;
        Some(Found::Token(token))
    }

    fn skip_spaces(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start_matches(is_space).len();
    }

    fn take(&mut self) -> Option<char> {
        let next = self.rest().chars().next()?;
        self.at += next.len_utf8();
        Some(next)
    }

    fn tag(&mut self) -> Option<Tag> {
        let rest = self.rest();
        let length = rest.find(|letter| is_space(letter) || matches!(letter, '/' | '>'))?;
        let mut tag = Tag {
            name: known(rest.get(..length)?).to_ascii_lowercase(),
            ..Tag::default()
        };
        self.at += length;
        loop {
            self.skip_spaces();
            if self.rest().starts_with('>') {
                self.at += 1;
                return Some(tag);
            }
            if self.rest().starts_with('/') {
                self.at += 1;
                if self.rest().is_empty() {
                    return None;
                }
                if self.rest().starts_with('>') {
                    self.at += 1;
                    tag.closes_itself = true;
                    return Some(tag);
                }
                continue;
            }
            self.attribute(&mut tag)?;
        }
    }

    fn attribute(&mut self, tag: &mut Tag) -> Option<()> {
        let rest = self.rest();
        let first = rest.chars().next()?;
        let length = rest
            .char_indices()
            .skip(1)
            .find(|(_, letter)| is_space(*letter) || matches!(letter, '/' | '>' | '='))
            .map(|(at, _)| at)?;
        debug_assert!(!is_space(first), "spaces come before a name");
        let name = known(rest.get(..length)?).to_ascii_lowercase();
        self.at += length;
        self.skip_spaces();
        let mut value = String::new();
        if self.rest().starts_with('=') {
            self.at += 1;
            self.skip_spaces();
            match self.rest().chars().next()? {
                quote @ ('"' | '\'') => {
                    self.at += 1;
                    self.value(&mut value, |letter| letter == quote)?;
                    self.at += 1;
                }
                '>' => {}
                _ => self.value(&mut value, |letter| is_space(letter) || letter == '>')?,
            }
        } else if self.rest().is_empty() {
            return None;
        }
        if tag.attributes.iter().all(|(other, _)| *other != name) {
            tag.attributes.push((name, value));
        }
        Some(())
    }

    fn value(&mut self, value: &mut String, ends: impl Fn(char) -> bool) -> Option<()> {
        loop {
            let rest = self.rest();
            let length = rest.find(|letter| ends(letter) || matches!(letter, '&' | '\0'))?;
            value.push_str(rest.get(..length)?);
            self.at += length;
            if self.rest().starts_with('&') {
                self.reference(value, true)?;
            } else if self.rest().starts_with('\0') {
                value.push(UNKNOWN);
                self.at += 1;
            } else {
                return Some(());
            }
        }
    }

    fn reference(&mut self, text: &mut String, in_attribute: bool) -> Option<()> {
        let rest = self.after(1);
        let first = rest.chars().next();
        if first.is_none() && !self.is_last() {
            return None;
        }
        if first == Some('#') {
            return self.number(text);
        }
        let length = rest
            .bytes()
            .take(LONGEST_NAME)
            .take_while(u8::is_ascii_alphanumeric)
            .count();
        if length == rest.len() && length < LONGEST_NAME && !self.is_last() {
            return None;
        }
        let with_end = length + usize::from(rest.as_bytes().get(length) == Some(&b';'));
        for length in (1..=with_end).rev() {
            let Some(name) = rest.get(..length) else {
                continue;
            };
            let Some(meaning) = entities::find(name) else {
                continue;
            };
            let next = rest.as_bytes().get(length).copied();
            let goes_on = next.is_some_and(|next| next == b'=' || next.is_ascii_alphanumeric());
            if in_attribute && !name.ends_with(';') && goes_on {
                break;
            }
            text.push_str(meaning);
            self.at += 1 + length;
            return Some(());
        }
        text.push('&');
        self.at += 1;
        Some(())
    }

    fn number(&mut self, text: &mut String) -> Option<()> {
        let rest = self.after(2);
        let (skipped, radix) = if rest.starts_with(['x', 'X']) {
            (1, 16)
        } else {
            (0, 10)
        };
        let digits = rest.get(skipped..)?;
        let count = digits
            .find(|letter: char| !letter.is_digit(radix))
            .unwrap_or(digits.len());
        if count == digits.len() && !self.is_last() {
            return None;
        }
        if count == 0 {
            text.push_str("&#");
            self.at += 2;
            return Some(());
        }
        let value = digits
            .get(..count)?
            .chars()
            .filter_map(|digit| digit.to_digit(radix))
            .fold(0_u32, |value, digit| {
                value.saturating_mul(radix).saturating_add(digit)
            });
        let value = match value {
            0x80..=0x9F => OLD_LETTERS[(value - 0x80) as usize],
            0 => u32::MAX,
            _ => value,
        };
        text.push(char::from_u32(value).unwrap_or(UNKNOWN));
        let ends = digits.as_bytes().get(count) == Some(&b';');
        self.at += 2 + skipped + count + usize::from(ends);
        Some(())
    }

    fn closing(&self, at: usize) -> bool {
        let name = self.after(at + 2);
        let wanted = self.last_start.len();
        name.get(..wanted)
            .is_some_and(|name| name.eq_ignore_ascii_case(&self.last_start))
            && name
                .get(wanted..)
                .and_then(|after| after.chars().next())
                .is_some_and(|next| is_space(next) || matches!(next, '/' | '>'))
    }

    fn title(&mut self) -> Option<Found> {
        let mut text = String::new();
        loop {
            let rest = self.rest();
            let Some(plain) = rest.find(['<', '&', '\0']) else {
                text.push_str(rest);
                self.at = self.end();
                return self.is_last().then_some(Found::Token(Token::Text(text)));
            };
            text.push_str(rest.get(..plain)?);
            self.at += plain;
            if self.rest().starts_with('&') {
                self.reference(&mut text, false)?;
            } else if self.rest().starts_with('\0') {
                text.push(UNKNOWN);
                self.at += 1;
            } else if self.rest().starts_with("</") && self.closing(0) {
                return self.finish_raw(text);
            } else {
                text.push('<');
                self.at += 1;
            }
        }
    }

    fn finish_raw(&mut self, text: String) -> Option<Found> {
        if !text.is_empty() {
            return Some(Found::Token(Token::Text(text)));
        }
        self.at += 2;
        let tag = self.tag()?;
        self.mode = Mode::Data;
        Some(Found::Token(Token::End(tag)))
    }

    fn raw(&mut self) -> Option<Found> {
        let mut searched = 0;
        while let Some(at) = self.after(searched).find("</") {
            let at = searched + at;
            if self.closing(at) {
                return self.raw_until(at);
            }
            searched = at + 2;
        }
        self.raw_to_end()
    }

    fn raw_until(&mut self, at: usize) -> Option<Found> {
        let text = known(self.rest().get(..at)?);
        self.at += at;
        self.finish_raw(text)
    }

    fn raw_to_end(&mut self) -> Option<Found> {
        if !self.is_last() {
            return None;
        }
        let text = known(self.rest());
        self.at = self.end();
        Some(Found::Token(Token::Text(text)))
    }

    fn script(&mut self) -> Option<Found> {
        let mut escape = Escape::None;
        let mut dashes = 0;
        let mut at = 0;
        while let Some(&byte) = self.after(at).as_bytes().first() {
            match byte {
                b'-' => dashes += 1,
                b'>' if dashes >= 2 => {
                    escape = Escape::None;
                    dashes = 0;
                }
                b'<' => {
                    dashes = 0;
                    let rest = self.after(at);
                    if escape == Escape::None && rest.starts_with("<!--") {
                        escape = Escape::Once;
                        dashes = 2;
                        at += 4;
                        continue;
                    }
                    let closes = rest.starts_with("</") && self.names_script(at + 2);
                    if closes && escape == Escape::Twice {
                        escape = Escape::Once;
                    } else if escape != Escape::Twice && rest.starts_with("</") && self.closing(at)
                    {
                        return self.raw_until(at);
                    } else if escape == Escape::Once && self.names_script(at + 1) {
                        escape = Escape::Twice;
                    }
                }
                _ => dashes = 0,
            }
            at += 1;
            while !self.rest().is_char_boundary(at) {
                at += 1;
            }
        }
        self.raw_to_end()
    }

    fn names_script(&self, at: usize) -> bool {
        const SCRIPT: &str = "script";
        let rest = self.after(at);
        rest.get(..SCRIPT.len())
            .is_some_and(|name| name.eq_ignore_ascii_case(SCRIPT))
            && rest
                .get(SCRIPT.len()..)
                .and_then(|after| after.chars().next())
                .is_some_and(|next| is_space(next) || matches!(next, '/' | '>'))
    }

    fn doctype(&mut self) -> Option<Found> {
        let mut doctype = Doctype::default();
        let ended = self.fill_doctype(&mut doctype);
        if ended.is_none() {
            if !self.is_last() {
                return None;
            }
            doctype.is_broken = true;
            self.at = self.end();
        }
        Some(Found::Token(Token::Doctype(doctype)))
    }

    fn fill_doctype(&mut self, doctype: &mut Doctype) -> Option<()> {
        self.skip_spaces();
        if self.rest().starts_with('>') {
            self.at += 1;
            doctype.is_broken = true;
            return Some(());
        }
        let rest = self.rest();
        let length = rest
            .find(|letter| is_space(letter) || letter == '>')
            .unwrap_or(rest.len());
        if length > 0 {
            doctype.name = Some(known(rest.get(..length)?).to_ascii_lowercase());
        }
        self.at += length;
        self.skip_spaces();
        if self.rest().starts_with('>') {
            self.at += 1;
            return Some(());
        }
        let word = self.rest().get(..6);
        let is_public = word.is_some_and(|word| word.eq_ignore_ascii_case("public"));
        let is_system = word.is_some_and(|word| word.eq_ignore_ascii_case("system"));
        if !is_public && !is_system {
            doctype.is_broken = true;
            return self.skip_doctype();
        }
        self.at += 6;
        self.skip_spaces();
        if is_public {
            if !self.rest().starts_with(['"', '\'']) {
                doctype.is_broken = true;
                return self.skip_doctype();
            }
            self.quoted(&mut doctype.public, &mut doctype.is_broken)?;
            self.skip_spaces();
            if self.rest().starts_with('>') && doctype.public.is_some() {
                self.at += 1;
                return Some(());
            }
        }
        if doctype.is_broken {
            return self.skip_doctype();
        }
        if !self.rest().starts_with(['"', '\'']) {
            doctype.is_broken = true;
            return self.skip_doctype();
        }
        self.quoted(&mut doctype.system, &mut doctype.is_broken)?;
        self.skip_doctype()
    }

    fn quoted(&mut self, into: &mut Option<String>, is_broken: &mut bool) -> Option<()> {
        let quote = self.take()?;
        let rest = self.rest();
        let end = rest.find([quote, '>']).unwrap_or(rest.len());
        *into = Some(known(rest.get(..end)?));
        self.at += end;
        if self.rest().starts_with(quote) {
            self.at += 1;
        } else {
            *is_broken = true;
        }
        Some(())
    }

    fn skip_doctype(&mut self) -> Option<()> {
        let end = self.rest().find('>')?;
        self.at += end + 1;
        Some(())
    }
}

fn push_lines(into: &mut String, text: &str) {
    let mut rest = text;
    while let Some(at) = rest.find('\r') {
        into.push_str(rest.get(..at).unwrap_or_default());
        let after = rest.get(at + 1..).unwrap_or_default();
        if after.is_empty() {
            into.push('\r');
            return;
        }
        into.push('\n');
        rest = after.strip_prefix('\n').unwrap_or(after);
    }
    into.push_str(rest);
}
