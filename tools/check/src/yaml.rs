use crate::comments::{COMMENT, Found};
use crate::shell;

pub struct Script {
    pub first_line: usize,
    pub text: String,
}

#[derive(Default)]
struct LineState {
    quote: Option<char>,
    flow_depth: usize,
}

struct Parsed {
    comments: Vec<Found>,
    scripts: Vec<Script>,
}

pub fn comments(text: &str) -> Vec<Found> {
    let parsed = parse(text);
    let mut found = parsed.comments;
    for script in parsed.scripts {
        found.extend(
            shell::comments(&script.text)
                .into_iter()
                .map(|inner| Found {
                    line: script.first_line + inner.line - 1,
                    kind: inner.kind,
                }),
        );
    }
    found.sort_by_key(|found| found.line);
    found
}

pub fn scripts(text: &str) -> Vec<Script> {
    parse(text).scripts
}

fn parse(text: &str) -> Parsed {
    let mut parsed = Parsed {
        comments: Vec::new(),
        scripts: Vec::new(),
    };
    let mut state = LineState::default();
    let mut lines = text.lines().enumerate().peekable();
    while let Some((index, line)) = lines.next() {
        let starts_in_quotes = state.quote.is_some();
        let content = match comment_start(line, &mut state) {
            Some(at) => {
                parsed.comments.push(Found {
                    line: index + 1,
                    kind: COMMENT,
                });
                line.get(..at).unwrap_or_default()
            }
            None => line,
        };
        if starts_in_quotes || state.quote.is_some() {
            continue;
        }
        let entry = content.trim_start_matches([' ', '-']);
        let script = entry.strip_prefix("run:").map(str::trim);
        if !opens_block(content) {
            if let Some(command) = script {
                parsed.scripts.push(Script {
                    first_line: index + 1,
                    text: command.to_owned(),
                });
            }
            continue;
        }
        let parent_indent = if entry.contains(':') {
            content.len() - entry.len()
        } else {
            indent(content)
        };
        let mut block = String::new();
        while let Some((_, inner)) =
            lines.next_if(|(_, inner)| inner.trim().is_empty() || indent(inner) > parent_indent)
        {
            block.push_str(inner);
            block.push('\n');
        }
        if script.is_some() {
            parsed.scripts.push(Script {
                first_line: index + 2,
                text: block,
            });
        }
    }
    parsed
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn opens_block(content: &str) -> bool {
    content
        .split_whitespace()
        .next_back()
        .and_then(|last| last.strip_prefix(['|', '>']))
        .is_some_and(|rest| {
            rest.chars()
                .all(|character| matches!(character, '+' | '-' | '1'..='9'))
        })
}

fn comment_start(line: &str, state: &mut LineState) -> Option<usize> {
    let mut before = ' ';
    let mut value_starts = true;
    let mut characters = line.char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        if let Some(quote) = state.quote {
            let doubled = quote == '\''
                && character == '\''
                && characters.next_if(|&(_, next)| next == '\'').is_some();
            if quote == '"' && character == '\\' {
                characters.next();
            } else if character == quote && !doubled {
                state.quote = None;
                value_starts = false;
            }
            before = character;
            continue;
        }
        match character {
            '#' if before.is_whitespace() => return Some(at),
            '"' | '\'' if value_starts => state.quote = Some(character),
            '[' | '{' if value_starts || state.flow_depth > 0 => {
                state.flow_depth += 1;
                value_starts = true;
            }
            ']' | '}' if state.flow_depth > 0 => {
                state.flow_depth -= 1;
                value_starts = false;
            }
            ',' if state.flow_depth > 0 => value_starts = true,
            ':' | '-' | '?' => {
                value_starts = characters
                    .peek()
                    .is_none_or(|&(_, next)| next.is_whitespace());
            }
            _ if character.is_whitespace() => {}
            _ => value_starts = false,
        }
        before = character;
    }
    None
}
