use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::color::Color;
use crate::geometry::Insets;
use crate::icon::Icon;
use crate::view::{Capitals, Field, Key, Keyboard, Kind, Limits, Style, Submit, TouchUse, View};
use crate::wire::FIRST_SYSTEM_KEY;
use crate::words::Language;

const KEY_HEIGHT: f32 = 44.0;
const GAP: f32 = 6.0;
const FIRST_COMMAND: u32 = 0x11_0000;

const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const SYMBOLS: [&str; 3] = ["1234567890", "-/:;()₫&@\"", ".,?!'+=#"];
const NUMBERS: [&str; 3] = ["123", "456", "789"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    Text(String),
    Delete,
    Return,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Board {
    kind: Keyboard,
    submit: Submit,
    capitals: Capitals,
    shifted: bool,
    symbols: bool,
    script: Script,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Script {
    #[default]
    Fixed,
    Plain,
    Telex,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Command {
    Shift,
    Symbols,
    Delete,
    Return,
    Language,
}

const COMMANDS: [Command; 5] = [
    Command::Shift,
    Command::Symbols,
    Command::Delete,
    Command::Return,
    Command::Language,
];

impl Board {
    pub const HEIGHT: f32 = KEY_HEIGHT * 4.0 + GAP * 5.0;

    pub fn new(field: &Field, before: &str, telex: bool) -> Self {
        let mut board = Self {
            kind: field.keyboard,
            submit: field.submit,
            capitals: field.capitals,
            shifted: false,
            symbols: false,
            script: match (field.takes_words(), telex) {
                (false, _) => Script::Fixed,
                (true, false) => Script::Plain,
                (true, true) => Script::Telex,
            },
        };
        board.follow(before);
        board
    }

    pub const fn script(self) -> Script {
        self.script
    }

    pub fn follow(&mut self, before: &str) {
        let trimmed = before.trim_end_matches(' ');
        let has_gap = trimmed.len() < before.len();
        self.shifted = match self.capitals {
            Capitals::Never => false,
            Capitals::Always => true,
            Capitals::Words => before.is_empty() || has_gap || before.ends_with('\n'),
            Capitals::Sentences => {
                trimmed.is_empty()
                    || trimmed.ends_with('\n')
                    || (has_gap && trimmed.ends_with(['.', '!', '?']))
            }
        };
    }

    pub fn press(&mut self, key: Key) -> Option<Press> {
        let code = key.0.checked_sub(FIRST_SYSTEM_KEY)?;
        if let Some(letter) = char::from_u32(code) {
            self.shifted = false;
            return Some(Press::Text(letter.into()));
        }
        let command = usize::try_from(code.checked_sub(FIRST_COMMAND)?).ok()?;
        match COMMANDS.get(command)? {
            Command::Shift => {
                self.shifted = !self.shifted;
                None
            }
            Command::Symbols => {
                self.symbols = !self.symbols;
                None
            }
            Command::Language => {
                self.script = match self.script {
                    Script::Fixed => Script::Fixed,
                    Script::Plain => Script::Telex,
                    Script::Telex => Script::Plain,
                };
                None
            }
            Command::Delete => Some(Press::Delete),
            Command::Return => Some(Press::Return),
        }
    }

    pub fn view(self, language: Language) -> View {
        let rows = match self.kind {
            Keyboard::Letters | Keyboard::Email | Keyboard::Address => self.letter_rows(language),
            Keyboard::Number => number_rows(letter_key('.', 1.0)),
            Keyboard::Digits => number_rows(View::styled(
                Kind::Spacer,
                Style {
                    grow: Some(1.0),
                    ..Style::DEFAULT
                },
                Vec::new(),
            )),
            Keyboard::Phone => number_rows(letter_key('+', 1.0)),
        };
        let fill = Limits {
            smallest: 0.0,
            largest: Some(f32::MAX),
        };
        let style = Style {
            padding: Insets::all(GAP),
            gap: GAP,
            background: Some(Color::Surface),
            across: fill,
            touch: TouchUse::TAPS,
            key: Some(Key(u32::MAX)),
            ..Style::DEFAULT
        };
        View::styled(Kind::Column, style, rows)
    }

    fn letter_rows(self, language: Language) -> Vec<View> {
        let [first, second, third] = if self.symbols { SYMBOLS } else { LETTERS };
        let mut last = self.letters(third);
        if !self.symbols {
            last.insert(
                0,
                command_key(Command::Shift, icon("shift"), 1.5, self.shifted),
            );
        }
        last.push(command_key(Command::Delete, icon("erase"), 1.5, false));
        let switch = if self.symbols { "abc" } else { "123" };
        let (left, right) = match self.kind {
            Keyboard::Email => ('@', '.'),
            Keyboard::Address => ('/', '.'),
            _ => (',', '.'),
        };
        let submit = match self.submit {
            Submit::Return => icon("forward"),
            Submit::Done => label(language.word("Done")),
            Submit::Go => label(language.word("Go")),
            Submit::Next => label(language.word("Next")),
            Submit::Search => icon("search"),
            Submit::Send => label(language.word("Send")),
        };
        let fixed = self.script == Script::Fixed;
        let mut bottom = vec![
            command_key(Command::Symbols, label(switch), 2.0, false),
            letter_key(left, 1.0),
            letter_key(' ', if fixed { 4.0 } else { 3.0 }),
            letter_key(right, 1.0),
            command_key(Command::Return, submit, 2.0, false),
        ];
        if !fixed {
            let script = label(if self.script == Script::Telex {
                "VI"
            } else {
                "EN"
            });
            bottom.insert(1, command_key(Command::Language, script, 1.0, false));
        }
        vec![
            row(self.letters(first)),
            row(self.letters(second)),
            row(last),
            row(bottom),
        ]
    }

    fn letters(self, letters: &str) -> Vec<View> {
        letters
            .chars()
            .map(|letter| {
                if self.shifted {
                    letter.to_ascii_uppercase()
                } else {
                    letter
                }
            })
            .map(|letter| letter_key(letter, 1.0))
            .collect()
    }
}

fn number_rows(corner: View) -> Vec<View> {
    let mut rows: Vec<View> = NUMBERS
        .iter()
        .map(|digits| row(digits.chars().map(|digit| letter_key(digit, 1.0)).collect()))
        .collect();
    rows.push(row(vec![
        corner,
        letter_key('0', 1.0),
        command_key(Command::Delete, icon("erase"), 1.0, false),
    ]));
    rows
}

const fn row(keys: Vec<View>) -> View {
    View::styled(
        Kind::Row,
        Style {
            gap: GAP,
            ..Style::DEFAULT
        },
        keys,
    )
}

fn label(text: &str) -> View {
    View::new(Kind::Text(text.into()), Vec::new())
}

fn icon(name: &str) -> View {
    View::new(
        Icon::named(name).map_or(Kind::Spacer, Kind::Icon),
        Vec::new(),
    )
}

fn letter_key(letter: char, share: f32) -> View {
    let mut text = String::new();
    text.push(letter);
    key(u32::from(letter), label(&text), share, false)
}

fn command_key(command: Command, face: View, share: f32, active: bool) -> View {
    let code = (FIRST_COMMAND..)
        .zip(COMMANDS)
        .find_map(|(code, known)| (known == command).then_some(code))
        .unwrap_or(FIRST_COMMAND);
    key(code, face, share, active)
}

fn key(code: u32, face: View, share: f32, active: bool) -> View {
    let style = Style {
        height: Some(KEY_HEIGHT),
        grow: Some(share),
        background: Some(if active {
            Color::Separator
        } else {
            Color::Background
        }),
        touch: TouchUse::TAPS,
        key: Some(Key(FIRST_SYSTEM_KEY + code)),
        ..Style::DEFAULT
    };
    View::styled(Kind::Stack, style, vec![face])
}
