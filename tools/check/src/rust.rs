use crate::comments::{self, Cursor, Found};

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Text(String),
    Symbol(u8),
}

struct Placed {
    token: Token,
    line: usize,
}

const ASSEMBLY_MACROS: [&str; 3] = ["asm", "global_asm", "naked_asm"];

pub fn comments(text: &str) -> Vec<Found> {
    let mut cursor = Cursor::new(text);
    let mut tokens = Vec::new();
    if cursor.starts_with("#!") && !cursor.starts_with("#![") {
        cursor.skip_line();
    }
    while !cursor.done() {
        let line = cursor.line();
        if let Some(token) = next_token(&mut cursor) {
            tokens.push(Placed { token, line });
        }
    }
    let mut found = cursor.finish();
    found.extend(explanations_in_attributes(&tokens));
    found.extend(comments_in_assembly(&tokens));
    found.sort_by_key(|found| found.line);
    found
}

const fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

fn next_token(cursor: &mut Cursor<'_>) -> Option<Token> {
    match cursor.peek(0) {
        b'/' if cursor.peek(1) == b'/' => {
            cursor.line_comment();
            None
        }
        b'/' if cursor.peek(1) == b'*' => {
            skip_nested_comment(cursor);
            None
        }
        b'"' => Some(quoted(cursor)),
        b'\'' => {
            skip_character_or_lifetime(cursor);
            None
        }
        byte if is_word(byte) => Some(word_or_prefixed_text(cursor)),
        byte => {
            cursor.advance(1);
            (!byte.is_ascii_whitespace()).then_some(Token::Symbol(byte))
        }
    }
}

fn skip_nested_comment(cursor: &mut Cursor<'_>) {
    cursor.report(comments::COMMENT);
    let mut depth = 0_usize;
    while !cursor.done() {
        if cursor.starts_with("/*") {
            depth += 1;
            cursor.advance(2);
        } else if cursor.starts_with("*/") {
            depth -= 1;
            cursor.advance(2);
            if depth == 0 {
                return;
            }
        } else {
            cursor.advance(1);
        }
    }
}

fn skip_character_or_lifetime(cursor: &mut Cursor<'_>) {
    cursor.advance(1);
    let character_length = std::str::from_utf8(cursor.rest())
        .ok()
        .and_then(|rest| rest.chars().next())
        .map_or(1, char::len_utf8);
    if cursor.peek(0) == b'\\' {
        cursor.skip_escaped_until("'");
    } else if cursor.peek(character_length) == b'\'' {
        cursor.advance(character_length + 1);
    }
}

fn quoted(cursor: &mut Cursor<'_>) -> Token {
    cursor.advance(1);
    let start = cursor.rest();
    let from = cursor.at;
    cursor.skip_escaped_until("\"");
    let content = start
        .get(..(cursor.at - from).saturating_sub(1))
        .unwrap_or_default();
    Token::Text(String::from_utf8_lossy(content).replace("\\n", "\n"))
}

fn word_or_prefixed_text(cursor: &mut Cursor<'_>) -> Token {
    let length = cursor
        .rest()
        .iter()
        .take_while(|&&byte| is_word(byte))
        .count();
    let word =
        String::from_utf8_lossy(cursor.rest().get(..length).unwrap_or_default()).into_owned();
    cursor.advance(length);
    let hashes = cursor
        .rest()
        .iter()
        .take_while(|&&byte| byte == b'#')
        .count();
    match word.as_str() {
        "r" | "br" | "cr" if cursor.peek(hashes) == b'"' => {
            cursor.advance(hashes + 1);
            let end = format!("\"{}", "#".repeat(hashes));
            let start = cursor.rest();
            let from = cursor.at;
            cursor.skip_until(&end);
            let content = start
                .get(..(cursor.at - from).saturating_sub(end.len()))
                .unwrap_or_default();
            Token::Text(String::from_utf8_lossy(content).into_owned())
        }
        "b" | "c" if cursor.peek(0) == b'"' => quoted(cursor),
        _ => Token::Word(word),
    }
}

fn explanations_in_attributes(tokens: &[Placed]) -> Vec<Found> {
    let mut found = Vec::new();
    let mut depth = 0_usize;
    for (index, placed) in tokens.iter().enumerate() {
        let next = |ahead: usize| tokens.get(index + ahead).map(|placed| &placed.token);
        match &placed.token {
            Token::Symbol(b'[') if depth > 0 || opens_attribute(tokens, index) => depth += 1,
            Token::Symbol(b']') if depth > 0 => depth -= 1,
            Token::Word(word)
                if depth > 0
                    && matches!(word.as_str(), "doc" | "reason")
                    && next(1) == Some(&Token::Symbol(b'='))
                    && next(2) != Some(&Token::Symbol(b'=')) =>
            {
                found.push(Found {
                    line: placed.line,
                    kind: "explanation in an attribute",
                });
            }
            _ => {}
        }
    }
    found
}

fn opens_attribute(tokens: &[Placed], bracket: usize) -> bool {
    let before = |back: usize| {
        bracket
            .checked_sub(back)
            .and_then(|index| tokens.get(index))
            .map(|placed| &placed.token)
    };
    before(1) == Some(&Token::Symbol(b'#'))
        || (before(1) == Some(&Token::Symbol(b'!')) && before(2) == Some(&Token::Symbol(b'#')))
}

fn comments_in_assembly(tokens: &[Placed]) -> Vec<Found> {
    let mut found = Vec::new();
    for (index, window) in tokens.windows(3).enumerate() {
        let [name, bang, open] = window else { continue };
        let is_assembly =
            matches!(&name.token, Token::Word(word) if ASSEMBLY_MACROS.contains(&word.as_str()));
        if !is_assembly
            || bang.token != Token::Symbol(b'!')
            || !matches!(open.token, Token::Symbol(b'(' | b'[' | b'{'))
        {
            continue;
        }
        let mut depth = 0_usize;
        for placed in tokens.iter().skip(index + 2) {
            match &placed.token {
                Token::Symbol(b'(' | b'[' | b'{') => depth += 1,
                Token::Symbol(b')' | b']' | b'}') => depth -= 1,
                Token::Text(text) => {
                    found.extend(comments::assembly(text).into_iter().map(|inner| Found {
                        line: placed.line + inner.line - 1,
                        kind: "comment in inline assembly",
                    }));
                }
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
    }
    found
}
