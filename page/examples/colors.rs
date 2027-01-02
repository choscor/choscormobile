use std::{env, fs};

use choscormobile_page::css::color::{Color, Palette};
use choscormobile_page::css::tokens::Cursor;
use choscormobile_ui::Rgba;

fn read(text: &str) -> Option<Rgba> {
    let mut cursor = Cursor::new(text);
    let color = Color::read(&mut cursor).filter(|_| cursor.is_finished())?;
    Some(color.resolve(&Palette::new(Rgba::from_hex(0xFFFF_0000), false)))
}

fn quoted(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut letters = line.chars();
    while let Some(quote) = letters.find(|letter| matches!(letter, '"' | '\'' | '`')) {
        found.push(letters.by_ref().take_while(|next| *next != quote).collect());
    }
    found
}

fn close(one: Rgba, two: Rgba) -> bool {
    let parts = |color: Rgba| [color.red, color.green, color.blue, color.alpha];
    let pairs = parts(one).into_iter().zip(parts(two));
    pairs.into_iter().all(|(one, two)| one.abs_diff(two) <= 1)
}

fn main() {
    let (mut passed, mut failed) = (0, 0);
    for file in env::args().skip(1) {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for line in text.lines().filter(|line| !line.contains("${")) {
            let wrong = line.contains("invalid");
            let mut parts = quoted(line);
            if !wrong && parts.first().is_some_and(|name| name == "color") {
                parts.remove(0);
            }
            let (source, wanted) = match parts.as_slice() {
                [source, wanted, ..] if !wrong && read(wanted).is_some() => (source, read(wanted)),
                [name, source, ..] if wrong && name == "color" => (source, None),
                [source, ..] if wrong && line.trim_start().starts_with('[') => (source, None),
                _ => continue,
            };
            let found = read(source);
            let is_right = match (found, wanted) {
                (Some(found), Some(wanted)) => close(found, wanted),
                (found, wanted) => found == wanted,
            };
            if is_right {
                passed += 1;
            } else {
                failed += 1;
                println!("{file}: {source}\n  found {found:?}\n  wanted {wanted:?}");
            }
        }
    }
    println!("{passed} passed, {failed} failed");
}
