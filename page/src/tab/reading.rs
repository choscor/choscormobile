use alloc::string::String;

const LOOKS_FOR_CHARSET: usize = 1024;
const WESTERN: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];
const VIETNAMESE: [(u8, char); 14] = [
    (0xC3, 'Ă'),
    (0xCC, '\u{300}'),
    (0xD0, 'Đ'),
    (0xD2, '\u{309}'),
    (0xD5, 'Ơ'),
    (0xDD, 'Ư'),
    (0xDE, '\u{303}'),
    (0xE3, 'ă'),
    (0xEC, '\u{301}'),
    (0xF0, 'đ'),
    (0xF2, '\u{323}'),
    (0xF5, 'ơ'),
    (0xFD, 'ư'),
    (0xFE, '₫'),
];

fn stated(file: &[u8]) -> Option<String> {
    let start = file.get(..LOOKS_FOR_CHARSET).unwrap_or(file);
    let start = String::from_utf8_lossy(start).to_ascii_lowercase();
    let (_, after) = start.split_once("charset=")?;
    let name = after.trim_start_matches(['"', '\'', ' ']);
    let end = name.find(|letter: char| !letter.is_ascii_alphanumeric() && !"-_".contains(letter));
    Some(String::from(name.get(..end.unwrap_or(name.len()))?))
}

fn wide(file: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = file.as_chunks().0.iter().map(|pair| unit(*pair));
    char::decode_utf16(units)
        .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

#[must_use]
pub fn read(file: &[u8], charset: Option<&str>) -> String {
    composed(decoded(file, charset))
}

fn decoded(file: &[u8], charset: Option<&str>) -> String {
    match file {
        [0xEF, 0xBB, 0xBF, rest @ ..] => return String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, rest @ ..] => return wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => return wide(rest, u16::from_be_bytes),
        _ => {}
    }
    let name = charset.map(str::to_ascii_lowercase);
    let name = name.or_else(|| stated(file)).unwrap_or_default();
    let is_vietnamese = matches!(name.as_str(), "windows-1258" | "cp1258" | "x-cp1258");
    let is_western = matches!(
        name.as_str(),
        "iso-8859-1" | "latin1" | "windows-1252" | "cp1252" | "us-ascii" | "ascii"
    );
    if !is_western && !is_vietnamese {
        return String::from_utf8_lossy(file).into_owned();
    }
    let letters = file.iter().map(|byte| {
        let known = VIETNAMESE.iter().find(|(held, _)| held == byte);
        match (known, byte) {
            (Some((_, letter)), _) if is_vietnamese => *letter,
            (_, 0x80..=0x9F) => WESTERN[usize::from(byte - 0x80)],
            _ => char::from(*byte),
        }
    });
    letters.collect()
}

const MARKS: [(char, &str, &str); 11] = [
    ('\u{300}', "aăâeêioôơuưy", "àằầèềìòồờùừỳ"),
    ('\u{301}', "aăâeêioôơuưycn", "áắấéếíóốớúứýćń"),
    ('\u{309}', "aăâeêioôơuưy", "ảẳẩẻểỉỏổởủửỷ"),
    ('\u{303}', "aăâeêioôơuưyn", "ãẵẫẽễĩõỗỡũữỹñ"),
    ('\u{323}', "aăâeêioôơuưy", "ạặậẹệịọộợụựỵ"),
    ('\u{302}', "aeoạẹọ", "âêôậệộ"),
    ('\u{306}', "aạ", "ăặ"),
    ('\u{31B}', "ou", "ơư"),
    ('\u{308}', "aeiouy", "äëïöüÿ"),
    ('\u{30A}', "a", "å"),
    ('\u{327}', "c", "ç"),
];

fn with_mark(letter: char, mark: char) -> Option<char> {
    let (_, plain, marked) = MARKS.iter().find(|(held, ..)| *held == mark)?;
    let small = letter.to_lowercase().next()?;
    let place = plain.chars().position(|held| held == small)?;
    let found = marked.chars().nth(place)?;
    if small == letter {
        Some(found)
    } else {
        found.to_uppercase().next()
    }
}

fn composed(text: String) -> String {
    if !text.contains(|letter| matches!(letter, '\u{300}'..='\u{36F}')) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        let joined = match letter {
            '\u{300}'..='\u{36F}' => out.chars().last().and_then(|last| with_mark(last, letter)),
            _ => None,
        };
        if joined.is_some() {
            out.pop();
        }
        out.push(joined.unwrap_or(letter));
    }
    out
}
