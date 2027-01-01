use crate::comments::{Cursor, Found};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Script,
    Parentheses,
    Backticks,
    Quotes,
    Parameter,
    Arithmetic,
    Case,
}

struct HereDocument {
    end: Vec<u8>,
    strip_tabs: bool,
}

struct Shell<'a> {
    cursor: Cursor<'a>,
    stack: Vec<Context>,
    pending: Vec<HereDocument>,
}

pub fn comments(text: &str) -> Vec<Found> {
    let mut shell = Shell {
        cursor: Cursor::new(text),
        stack: Vec::new(),
        pending: Vec::new(),
    };
    if shell.cursor.starts_with("#!") {
        shell.cursor.skip_line();
    }
    while !shell.cursor.done() {
        shell.step();
    }
    shell.cursor.finish()
}

fn is_tool_directive(line: &[u8]) -> bool {
    const KEYS: [&str; 5] = ["disable=", "enable=", "source=", "source-path=", "shell="];
    std::str::from_utf8(line)
        .ok()
        .and_then(|line| line.strip_prefix("# shellcheck "))
        .is_some_and(|directive| {
            KEYS.iter().any(|key| directive.starts_with(key))
                && !directive.trim_end().contains(char::is_whitespace)
        })
}

const fn separates_words(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b';' | b'&' | b'|' | b'(' | b')' | b'`')
}

impl Shell<'_> {
    fn context(&self) -> Context {
        self.stack.last().copied().unwrap_or(Context::Script)
    }

    fn enter(&mut self, context: Context, length: usize) {
        self.stack.push(context);
        self.cursor.advance(length);
    }

    fn leave(&mut self, length: usize) {
        self.stack.pop();
        self.cursor.advance(length);
    }

    fn step(&mut self) {
        if self.cursor.peek(0) == b'\\' {
            self.cursor.advance(2);
        } else if self.cursor.starts_with("$((") {
            self.stack.push(Context::Arithmetic);
            self.enter(Context::Arithmetic, 3);
        } else if self.cursor.starts_with("$(") {
            self.enter(Context::Parentheses, 2);
        } else if self.cursor.starts_with("${") {
            self.enter(Context::Parameter, 2);
        } else if self.cursor.peek(0) == b'`' {
            if self.context() == Context::Backticks {
                self.leave(1);
            } else {
                self.enter(Context::Backticks, 1);
            }
        } else {
            match self.context() {
                Context::Quotes => self.step_in_quotes(),
                Context::Parameter => self.step_in_parameter(),
                Context::Arithmetic => self.step_in_arithmetic(),
                _ => self.step_in_code(),
            }
        }
    }

    fn step_in_quotes(&mut self) {
        if self.cursor.peek(0) == b'"' {
            self.leave(1);
        } else {
            self.cursor.advance(1);
        }
    }

    fn step_in_parameter(&mut self) {
        let inside_quotes = self.stack.iter().rev().nth(1) == Some(&Context::Quotes);
        match self.cursor.peek(0) {
            b'}' => self.leave(1),
            b'"' => self.enter(Context::Quotes, 1),
            b'\'' if !inside_quotes => self.skip_single_quotes(),
            _ => self.cursor.advance(1),
        }
    }

    fn step_in_arithmetic(&mut self) {
        match self.cursor.peek(0) {
            b'(' => self.enter(Context::Arithmetic, 1),
            b')' => self.leave(1),
            _ => self.cursor.advance(1),
        }
    }

    fn step_in_code(&mut self) {
        let starts_word = separates_words(self.cursor.previous());
        match self.cursor.peek(0) {
            b'#' if starts_word => {
                if is_tool_directive(self.cursor.rest_of_line()) {
                    self.cursor.skip_line();
                } else {
                    self.cursor.line_comment();
                }
            }
            b'\'' => self.skip_single_quotes(),
            b'$' if self.cursor.peek(1) == b'\'' => {
                self.cursor.advance(2);
                self.cursor.skip_escaped_until("'");
            }
            b'"' => self.enter(Context::Quotes, 1),
            b'(' if self.cursor.peek(1) == b'(' && starts_word => {
                self.stack.push(Context::Arithmetic);
                self.enter(Context::Arithmetic, 2);
            }
            b'(' => self.enter(Context::Parentheses, 1),
            b')' if self.context() == Context::Parentheses => self.leave(1),
            b'<' if self.cursor.starts_with("<<<") => self.cursor.advance(3),
            b'<' if self.cursor.starts_with("<<") => self.open_here_document(),
            b'\n' => {
                self.cursor.advance(1);
                self.skip_here_documents();
            }
            b'c' if starts_word && self.at_word("case") => self.enter(Context::Case, 4),
            b'e' if starts_word && self.at_word("esac") && self.context() == Context::Case => {
                self.leave(4);
            }
            _ => self.cursor.advance(1),
        }
    }

    fn at_word(&self, word: &str) -> bool {
        self.cursor.starts_with(word)
            && (separates_words(self.cursor.peek(word.len()))
                || self.cursor.rest().len() == word.len())
    }

    fn skip_single_quotes(&mut self) {
        self.cursor.advance(1);
        self.cursor.skip_until("'");
    }

    fn open_here_document(&mut self) {
        self.cursor.advance(2);
        let strip_tabs = self.cursor.peek(0) == b'-';
        if strip_tabs {
            self.cursor.advance(1);
        }
        while matches!(self.cursor.peek(0), b' ' | b'\t') {
            self.cursor.advance(1);
        }
        let word = self
            .cursor
            .rest()
            .split(|&byte| separates_words(byte) || matches!(byte, b'<' | b'>'))
            .next()
            .unwrap_or_default();
        self.cursor.advance(word.len());
        let end = word
            .iter()
            .copied()
            .filter(|byte| !matches!(byte, b'"' | b'\'' | b'\\'))
            .collect();
        self.pending.push(HereDocument { end, strip_tabs });
    }

    fn skip_here_documents(&mut self) {
        for document in std::mem::take(&mut self.pending) {
            while !self.cursor.done() {
                let line = self.cursor.rest_of_line();
                let tabs = line.iter().take_while(|&&byte| byte == b'\t').count();
                let start = if document.strip_tabs { tabs } else { 0 };
                let ended = line.get(start..) == Some(document.end.as_slice());
                self.cursor.advance(line.len() + 1);
                if ended {
                    break;
                }
            }
        }
    }
}
