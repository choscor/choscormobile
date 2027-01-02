use crate::files::Language;
use crate::{rust, shell, svg, yaml};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub line: usize,
    pub kind: &'static str,
}

pub const COMMENT: &str = "comment";

pub fn find(language: Language, text: &str) -> Vec<Found> {
    match language {
        Language::Rust => rust::comments(text),
        Language::Assembly => assembly(text),
        Language::Cpp => cpp(text),
        Language::LinkerScript => linker_script(text),
        Language::Toml => toml(text),
        Language::CargoLock => toml(text)
            .into_iter()
            .filter(|found| !is_cargo_lock_header(text, found.line))
            .collect(),
        Language::Yaml => yaml::comments(text),
        Language::Shell => shell::comments(text),
        Language::Luau => luau(text),
        Language::Json => json(text),
        Language::HashLines => hash_lines(text),
        Language::Markdown => markdown(text),
        Language::Html => html(text),
        Language::Svg => svg::problems(text),
        Language::Licence | Language::Font | Language::Packed => Vec::new(),
    }
}

pub struct Cursor<'a> {
    bytes: &'a [u8],
    pub at: usize,
    line: usize,
    found: Vec<Found>,
}

impl<'a> Cursor<'a> {
    pub const fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            at: 0,
            line: 1,
            found: Vec::new(),
        }
    }

    pub const fn line(&self) -> usize {
        self.line
    }

    pub fn peek(&self, ahead: usize) -> u8 {
        self.bytes.get(self.at + ahead).copied().unwrap_or(0)
    }

    pub fn previous(&self) -> u8 {
        self.at
            .checked_sub(1)
            .and_then(|at| self.bytes.get(at))
            .copied()
            .unwrap_or(b'\n')
    }

    pub const fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }

    pub fn starts_with(&self, prefix: &str) -> bool {
        self.rest().starts_with(prefix.as_bytes())
    }

    pub fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or_default()
    }

    pub fn rest_of_line(&self) -> &'a [u8] {
        self.rest()
            .split(|&byte| byte == b'\n')
            .next()
            .unwrap_or_default()
    }

    pub fn advance(&mut self, count: usize) {
        for _ in 0..count {
            if self.peek(0) == b'\n' && !self.done() {
                self.line += 1;
            }
            self.at += 1;
        }
    }

    pub fn skip_line(&mut self) {
        self.at += self.rest_of_line().len();
    }

    pub fn skip_until(&mut self, end: &str) {
        while !self.done() && !self.starts_with(end) {
            self.advance(1);
        }
        self.advance(end.len());
    }

    pub fn skip_escaped_until(&mut self, end: &str) {
        while !self.done() && !self.starts_with(end) {
            self.advance(if self.peek(0) == b'\\' { 2 } else { 1 });
        }
        self.advance(end.len());
    }

    pub fn at_line_start(&self) -> bool {
        self.bytes
            .get(..self.at)
            .unwrap_or_default()
            .iter()
            .rev()
            .take_while(|&&byte| byte != b'\n')
            .all(u8::is_ascii_whitespace)
    }

    pub fn report(&mut self, kind: &'static str) {
        self.found.push(Found {
            line: self.line,
            kind,
        });
    }

    pub fn line_comment(&mut self) {
        self.report(COMMENT);
        self.skip_line();
    }

    pub fn block_comment(&mut self, end: &str) {
        self.report(COMMENT);
        self.advance(2);
        self.skip_until(end);
    }

    pub fn finish(self) -> Vec<Found> {
        self.found
    }
}

pub fn assembly(text: &str) -> Vec<Found> {
    const PREPROCESSOR: [&str; 10] = [
        "#include", "#define", "#undef", "#if", "#ifdef", "#ifndef", "#elif", "#else", "#endif",
        "#error",
    ];
    let mut cursor = Cursor::new(text);
    while !cursor.done() {
        let first_word = || {
            cursor
                .rest_of_line()
                .split(u8::is_ascii_whitespace)
                .next()
                .unwrap_or_default()
        };
        match cursor.peek(0) {
            b'"' => {
                cursor.advance(1);
                cursor.skip_escaped_until("\"");
            }
            b'\'' => cursor.advance(if cursor.peek(1) == b'\\' { 3 } else { 2 }),
            b'/' if cursor.peek(1) == b'/' => cursor.line_comment(),
            b'/' if cursor.peek(1) == b'*' => cursor.block_comment("*/"),
            b'#' if cursor.at_line_start()
                && !PREPROCESSOR
                    .iter()
                    .any(|word| word.as_bytes() == first_word()) =>
            {
                cursor.line_comment();
            }
            _ => cursor.advance(1),
        }
    }
    cursor.finish()
}

fn cpp(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while !cursor.done() {
        match cursor.peek(0) {
            b'"' if cursor.previous() == b'R' => {
                cursor.advance(1);
                let delimiter = cursor
                    .rest()
                    .split(|&byte| byte == b'(')
                    .next()
                    .unwrap_or_default();
                cursor.skip_until(&format!("){}\"", String::from_utf8_lossy(delimiter)));
            }
            b'\''
                if cursor.previous().is_ascii_alphanumeric()
                    && cursor.peek(1).is_ascii_alphanumeric()
                    && cursor.peek(2) != b'\'' =>
            {
                cursor.advance(1);
            }
            quote @ (b'"' | b'\'') => {
                cursor.advance(1);
                cursor.skip_escaped_until(char::from(quote).encode_utf8(&mut [0; 4]));
            }
            b'/' if cursor.peek(1) == b'/' => cursor.line_comment(),
            b'/' if cursor.peek(1) == b'*' => cursor.block_comment("*/"),
            _ => cursor.advance(1),
        }
    }
    cursor.finish()
}

fn linker_script(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while !cursor.done() {
        match cursor.peek(0) {
            b'"' => {
                cursor.advance(1);
                cursor.skip_until("\"");
            }
            b'/' if cursor.peek(1) == b'*' => cursor.block_comment("*/"),
            b'#' if cursor.at_line_start() => cursor.line_comment(),
            _ => cursor.advance(1),
        }
    }
    cursor.finish()
}

fn toml(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while !cursor.done() {
        if cursor.starts_with("\"\"\"") {
            cursor.advance(3);
            cursor.skip_escaped_until("\"\"\"");
        } else if cursor.starts_with("'''") {
            cursor.advance(3);
            cursor.skip_until("'''");
        } else {
            match cursor.peek(0) {
                b'"' => {
                    cursor.advance(1);
                    cursor.skip_escaped_until("\"");
                }
                b'\'' => {
                    cursor.advance(1);
                    cursor.skip_until("'");
                }
                b'#' => cursor.line_comment(),
                _ => cursor.advance(1),
            }
        }
    }
    cursor.finish()
}

fn is_cargo_lock_header(text: &str, line: usize) -> bool {
    const HEADER: [&str; 2] = [
        "# This file is automatically @generated by Cargo.",
        "# It is not intended for manual editing.",
    ];
    HEADER.get(line - 1) == text.lines().nth(line - 1).as_ref()
}

fn luau(text: &str) -> Vec<Found> {
    const DIRECTIVES: [&str; 5] = [
        "--!strict",
        "--!nonstrict",
        "--!nocheck",
        "--!native",
        "--!optimize 2",
    ];
    let long_bracket = |cursor: &Cursor<'_>, ahead: usize| {
        let equals = cursor
            .rest()
            .iter()
            .skip(ahead + 1)
            .take_while(|&&byte| byte == b'=')
            .count();
        (cursor.peek(ahead) == b'[' && cursor.peek(ahead + 1 + equals) == b'[').then_some(equals)
    };
    let mut cursor = Cursor::new(text);
    while !cursor.done() {
        match cursor.peek(0) {
            quote @ (b'"' | b'\'' | b'`') => {
                cursor.advance(1);
                cursor.skip_escaped_until(char::from(quote).encode_utf8(&mut [0; 4]));
            }
            b'-' if cursor.peek(1) == b'-' => {
                let directive = DIRECTIVES
                    .iter()
                    .any(|known| known.as_bytes() == cursor.rest_of_line().trim_ascii_end());
                if directive {
                    cursor.skip_line();
                } else if let Some(equals) = long_bracket(&cursor, 2) {
                    cursor.report(COMMENT);
                    cursor.skip_until(&format!("]{}]", "=".repeat(equals)));
                } else {
                    cursor.line_comment();
                }
            }
            b'[' => match long_bracket(&cursor, 0) {
                Some(equals) => cursor.skip_until(&format!("]{}]", "=".repeat(equals))),
                None => cursor.advance(1),
            },
            _ => cursor.advance(1),
        }
    }
    cursor.finish()
}

fn json(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    while !cursor.done() {
        match cursor.peek(0) {
            b'"' => {
                cursor.advance(1);
                cursor.skip_escaped_until("\"");
            }
            b'/' if cursor.peek(1) == b'*' => cursor.block_comment("*/"),
            b'/' | b'#' => cursor.line_comment(),
            _ => cursor.advance(1),
        }
    }
    cursor.finish()
}

fn hash_lines(text: &str) -> Vec<Found> {
    found_on_lines(text, |line| line.starts_with('#'))
}

fn markdown(text: &str) -> Vec<Found> {
    let mut fenced = false;
    found_on_lines(text, |line| {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        !fenced && line.split('`').step_by(2).any(|part| part.contains("<!--"))
    })
}

fn html(text: &str) -> Vec<Found> {
    found_on_lines(text, |line| {
        line.contains("<!--") || line.contains("/*") || line.trim_start().starts_with("//")
    })
}

fn found_on_lines(text: &str, mut matches: impl FnMut(&str) -> bool) -> Vec<Found> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| matches(line))
        .map(|(index, _)| Found {
            line: index + 1,
            kind: COMMENT,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Language, find};

    fn lines(language: Language, text: &str) -> Vec<usize> {
        find(language, text)
            .iter()
            .map(|found| found.line)
            .collect()
    }

    #[test]
    fn rust() {
        for clean in [
            "#!/usr/bin/env run\nfn a() {}",
            "#![no_std]",
            "const A: &str = \"https://a // b /* c */\";",
            "const A: &str = \"\\\" // b\";",
            "const A: &str = r#\"a \" // b\"#;",
            "const A: &[u8] = br\"\\\"; const B: &CStr = c\"//\";",
            "const A: char = '\"'; const B: char = '\\''; const C: u8 = b'/';",
            "fn a<'a>(b: &'a str) -> &'a str { b }",
            "const A: char = 'é'; const B: &str = \"//\";",
            "fn a() { let r#doc = 1; let doc = 2; }",
            "#[cfg(all())] fn a() { asm!(\"mov x0, #1\", \"b 1f\") }",
            "#[doc(hidden)] fn a() {}",
        ] {
            assert_eq!(lines(Language::Rust, clean), [0_usize; 0], "{clean}");
        }
        for (dirty, expected) in [
            ("\n// a", 2),
            ("fn a() {} /* b /* c */ d */", 1),
            ("//! a", 1),
            ("const A: char = '\"'; // b", 1),
            ("fn a<'a>() {} // b", 1),
            ("const A: &str = r\"\\\"; // b", 1),
            ("#![doc = \"a\"]", 1),
            ("#[cfg_attr(all(), doc = \"a\")]\nfn a() {}", 1),
            ("#[expect(dead_code, reason = \"a\")]\nfn a() {}", 1),
            ("global_asm!(\n\"nop\",\n\"nop // a\");", 3),
            ("global_asm!(\"nop\\n# a\");", 2),
        ] {
            assert_eq!(lines(Language::Rust, dirty), [expected], "{dirty}");
        }
    }

    #[test]
    fn shell() {
        for clean in [
            "#!/bin/sh\ntrue",
            "echo \"$#\" ${#a} ${a#b} a#b '# a' \"# b\" \\# c",
            "cat <<'EOF'\n# a\nEOF\ntrue",
            "cat <<-EOF\n\t# a\n\tEOF\ntrue",
            "a=\"$(echo \"b # c\")\"",
            "a=$((16#ff + 1 << 2))\ntrue",
            "a=$(case $b in x) echo c ;; esac)\necho \"# d\"",
            "# shellcheck disable=SC2034\na=1",
            "cat <<< '# a'",
            "echo $'it\\'s # a'",
            "a=${b:-\"# c\"}",
        ] {
            assert_eq!(lines(Language::Shell, clean), [0_usize; 0], "{clean}");
        }
        for (dirty, expected) in [
            ("true # a", 1),
            ("true;# a", 1),
            ("a=\"$(\n# b\ntrue)\"", 2),
            ("cat <<EOF\n# a\nEOF\n# b", 4),
            ("# shellcheck disable=SC2034 # because\na=1", 1),
            ("#!/bin/sh\n#!/bin/sh", 2),
            ("echo \"a\" # \"b", 1),
            ("case a in a) true ;; esac # b", 1),
            ("a=$((1 << 2)) # b", 1),
        ] {
            assert_eq!(lines(Language::Shell, dirty), [expected], "{dirty}");
        }
    }

    #[test]
    fn yaml() {
        for clean in [
            "a: \"b # c\"\nd: 'e '' # f'\ng: h#i",
            "a: [\"b # c\", 'd # e']",
            "- run: |\n    echo '# a'\n    cat <<EOF\n    # b\n    EOF\n  name: c",
            "description: |\n  # a\nb: c",
            "a: \"b\n  # c\"\nd: e",
        ] {
            assert_eq!(lines(Language::Yaml, clean), [0_usize; 0], "{clean}");
        }
        for (dirty, expected) in [
            ("a: b # c", 1),
            ("# a\nb: c", 1),
            ("run: echo 'a # b'", 1),
            ("- run: |\n    true\n    # a\n- b: c", 3),
            ("- run: |\n    true\n  # a\n- b: c", 3),
            ("a: don't # b", 1),
        ] {
            assert_eq!(lines(Language::Yaml, dirty), [expected], "{dirty}");
        }
    }

    #[test]
    fn other_languages() {
        for (language, clean) in [
            (Language::Assembly, "    mov x0, #1\n    .ascii \"// a\""),
            (Language::Assembly, "#include \"a.h\"\n    mov w0, '/'"),
            (Language::LinkerScript, "/DISCARD/ : { *(.a) }"),
            (
                Language::Toml,
                "a = \"# b\"\nc = '# d'\ne = \"\"\"\n# f\n\"\"\"",
            ),
            (
                Language::Luau,
                "--!strict\nlocal a = \"-- b\"\nlocal c = [[ -- d ]]",
            ),
            (Language::Luau, "local a = b - -c\nlocal d = `{a} -- e`"),
            (Language::Json, "{\"a\": \"// b\"}"),
            (
                Language::Cpp,
                "auto a = \"// b\"; int c = 1'000; char d = '\"';",
            ),
            (Language::Cpp, "auto a = R\"x(// \" )x\";"),
            (Language::Markdown, "# Title\n```html\n<!-- a -->\n```"),
        ] {
            assert_eq!(lines(language, clean), [0_usize; 0], "{clean}");
        }
        for (language, dirty, expected) in [
            (Language::Assembly, "nop\n  # a", 2),
            (Language::Assembly, "nop /* a\n*/", 1),
            (Language::LinkerScript, "a = 1;\n/* b */", 2),
            (Language::Toml, "a = \"b\" # c", 1),
            (Language::Luau, "local a = 1 --[[ b ]]", 1),
            (Language::Luau, "--[==[ ]] ]==]", 1),
            (Language::Luau, "--!anything", 1),
            (Language::Json, "{} // a", 1),
            (Language::Cpp, "char a = '\\''; // b", 1),
            (Language::Cpp, "int a = 1'000; /* b */", 1),
            (Language::HashLines, "a\n# b", 2),
            (Language::Html, "<p>a</p>\n<!-- b -->", 2),
        ] {
            assert_eq!(lines(language, dirty), [expected], "{dirty}");
        }
    }
}
