#[must_use]
pub const fn is_line_end(letter: u32) -> bool {
    matches!(letter, 0x0A | 0x0D | 0x2028 | 0x2029)
}

#[must_use]
pub const fn is_word(letter: u32) -> bool {
    matches!(letter, 0x30..=0x39 | 0x41..=0x5A | 0x5F | 0x61..=0x7A)
}

fn only(mut letters: impl Iterator<Item = char>) -> Option<u32> {
    let first = letters.next()?;
    letters.next().is_none().then_some(u32::from(first))
}

fn upper(letter: u32) -> u32 {
    let big = char::from_u32(letter).and_then(|letter| only(letter.to_uppercase()));
    big.unwrap_or(letter)
}

fn lower(letter: u32) -> u32 {
    let small = char::from_u32(letter).and_then(|letter| only(letter.to_lowercase()));
    small.unwrap_or(letter)
}

pub fn canonical(letter: u32, is_unicode: bool) -> u32 {
    if letter < 128 {
        let is_small = matches!(letter, 0x61..=0x7A);
        let is_big = matches!(letter, 0x41..=0x5A);
        return match (is_unicode, is_small, is_big) {
            (false, true, _) => letter - 32,
            (true, _, true) => letter + 32,
            _ => letter,
        };
    }
    if is_unicode {
        return match letter {
            0x130 | 0x131 => letter,
            0x1E9E => 0xDF,
            _ => lower(upper(letter)),
        };
    }
    let big = upper(letter);
    if big < 128 { letter } else { big }
}

pub fn alike(letter: u32, is_unicode: bool) -> impl Iterator<Item = u32> {
    let own = canonical(letter, is_unicode);
    let small = lower(own);
    let others = match small {
        0x73 | 0x17F => 0x17F,
        0x6B | 0x212A => 0x212A,
        0xE5 | 0x212B => 0x212B,
        0xB5 | 0x3BC => 0xB5,
        0x3C9 => 0x2126,
        0x3C3 | 0x3C2 => 0x3C2,
        0x3B8 | 0x3D1 => 0x3D1,
        0xDF => 0x1E9E,
        _ => small,
    };
    let second = if small == 0x3B8 { 0x3F4 } else { letter };
    [letter, own, small, upper(small), others, second]
        .into_iter()
        .filter(move |other| canonical(*other, is_unicode) == own)
}
