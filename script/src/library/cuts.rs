use crate::letters::Letters;
use alloc::vec::Vec;

const JOINER: u32 = 0x200D;

const fn is_mark(letter: u32) -> bool {
    matches!(letter,
        0x300..=0x36F | 0x483..=0x489 | 0x591..=0x5BD | 0x610..=0x61A | 0x64B..=0x65F
        | 0x93A..=0x93C | 0x93E..=0x94F | 0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200C | 0x20D0..=0x20FF | 0x3099 | 0x309A
        | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F
        | 0xE0100..=0xE01EF)
}

const fn is_flag(letter: u32) -> bool {
    matches!(letter, 0x1F1E6..=0x1F1FF)
}

const fn is_picture(letter: u32) -> bool {
    matches!(letter, 0x203C..=0x3299 | 0x1F000..=0x1FAFF)
}

const fn is_control(letter: u32) -> bool {
    letter < 0x20 || letter == 0x7F
}

fn graphemes(text: &Letters) -> Vec<(usize, usize, u32)> {
    let mut all: Vec<(usize, usize, u32)> = Vec::new();
    let mut place = 0;
    let (mut last, mut flags) = (0, 0);
    while let Some((letter, size)) = text.letter_at(place) {
        let end = place + size;
        let joins = place > 0
            && (last == 0xD && letter == 0xA
                || !is_control(last)
                    && (is_mark(letter)
                        || letter == JOINER
                        || last == JOINER && is_picture(letter)
                        || is_flag(letter) && is_flag(last) && flags % 2 == 1));
        flags = if is_flag(letter) { flags + 1 } else { 0 };
        match all.last_mut() {
            Some(piece) if joins => piece.1 = end,
            _ => all.push((place, end, letter)),
        }
        last = letter;
        place = end;
    }
    all
}

fn is_word(letter: u32) -> bool {
    letter == 0x5F || char::from_u32(letter).is_some_and(char::is_alphanumeric)
}

const fn is_dense(letter: u32) -> bool {
    matches!(letter, 0x3040..=0x30FF | 0x3400..=0x9FFF)
}

pub fn cuts(text: &Letters, kind: &str) -> Vec<(usize, usize, bool)> {
    let pieces = graphemes(text);
    let mut all: Vec<(usize, usize, bool)> = Vec::new();
    let (mut last, mut has_ended) = (0, false);
    for (place, &(start, end, letter)) in pieces.iter().enumerate() {
        let next = pieces.get(place + 1).map_or(0, |piece| piece.2);
        let joins = match kind {
            "word" => {
                let is_inner =
                    matches!(letter, 0x27 | 0x2E | 0x2C | 0x2019) && is_word(last) && is_word(next);
                let was_inner = matches!(last, 0x27 | 0x2E | 0x2C | 0x2019)
                    && is_word(letter)
                    && all.last().is_some_and(|piece| piece.2);
                let is_plain = is_word(letter) && !is_dense(letter);
                is_plain && is_word(last) && !is_dense(last)
                    || is_inner
                    || was_inner
                    || letter == 0x20 && last == 0x20
            }
            "sentence" => {
                let is_space = matches!(letter, 0x20 | 0x9 | 0xA | 0xD | 0xA0);
                let is_mark = matches!(letter, 0x21 | 0x2E | 0x3F | 0x22 | 0x27 | 0x29 | 0x2026);
                let was_line = last == 0xA;
                !was_line && (!has_ended || is_space || is_mark)
            }
            _ => false,
        };
        let ends = matches!(
            letter,
            0x21 | 0x2E | 0x3F | 0x2026 | 0x3002 | 0xFF01 | 0xFF1F
        );
        let was_word = matches!(last, 0x20 | 0x9 | 0xA0);
        has_ended = ends || has_ended && !(is_word(letter) && (was_word || !joins));
        match all.last_mut() {
            Some(piece) if joins => piece.1 = end,
            _ => all.push((start, end, is_word(letter))),
        }
        last = letter;
    }
    all
}
