use alloc::string::String;

pub const LONGEST_NAME: usize = 24;
const PUNCTUATION: &str = " -'&.,+!?:()";
const ACCENTED: [(char, &str); 7] = [
    ('a', "àáảãạăằắẳẵặâầấẩẫậ"),
    ('d', "đ"),
    ('e', "èéẻẽẹêềếểễệ"),
    ('i', "ìíỉĩị"),
    ('o', "òóỏõọôồốổỗộơờớởỡợ"),
    ('u', "ùúủũụưừứửữự"),
    ('y', "ỳýỷỹỵ"),
];
const TWINS: [(&str, &str); 7] = [
    ("0", "o"),
    ("1", "l"),
    ("i", "l"),
    ("5", "s"),
    ("8", "b"),
    ("rn", "m"),
    ("vv", "w"),
];

#[must_use]
pub fn is_name(name: &str) -> bool {
    name.chars().count() <= LONGEST_NAME
        && name.trim() == name
        && name.chars().any(|letter| plain(letter).is_some())
        && name
            .chars()
            .all(|letter| plain(letter).is_some() || PUNCTUATION.contains(letter))
}

#[must_use]
pub fn looks_like(one: &str, other: &str) -> bool {
    shape(one) == shape(other)
}

fn plain(letter: char) -> Option<char> {
    if letter.is_ascii_alphanumeric() {
        return Some(letter.to_ascii_lowercase());
    }
    let small = letter.to_lowercase().next()?;
    ACCENTED
        .iter()
        .find(|(_, accented)| accented.contains(small))
        .map(|(plain, _)| *plain)
}

fn shape(name: &str) -> String {
    let letters: String = name.chars().filter_map(plain).collect();
    TWINS
        .iter()
        .fold(letters, |shape, (from, into)| shape.replace(from, into))
}
