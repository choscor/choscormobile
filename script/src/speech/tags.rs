use super::tongues::{TONGUES, Tongue};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tag {
    pub language: String,
    pub script: String,
    pub region: String,
    pub variants: Vec<String>,
    pub keys: Vec<(String, String)>,
    pub others: Vec<String>,
}

const LIKELY: &[(&str, &str, &str)] = &[
    ("en", "Latn", "US"),
    ("vi", "Latn", "VN"),
    ("de", "Latn", "DE"),
    ("fr", "Latn", "FR"),
    ("es", "Latn", "ES"),
    ("it", "Latn", "IT"),
    ("pt", "Latn", "BR"),
    ("id", "Latn", "ID"),
    ("ja", "Jpan", "JP"),
    ("ko", "Kore", "KR"),
    ("zh", "Hans", "CN"),
    ("ru", "Cyrl", "RU"),
    ("th", "Thai", "TH"),
    ("ar", "Arab", "EG"),
    ("he", "Hebr", "IL"),
    ("hi", "Deva", "IN"),
];

const RENAMED: &[(&str, &str)] = &[
    ("iw", "he"),
    ("in", "id"),
    ("ji", "yi"),
    ("jw", "jv"),
    ("mo", "ro"),
    ("cmn", "zh"),
];

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first
        .into_iter()
        .chain(letters.map(|letter| letter.to_ascii_lowercase()))
        .collect()
}

fn is_word(text: &str, sizes: core::ops::RangeInclusive<usize>) -> bool {
    sizes.contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn is_letters(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_alphabetic())
}

pub fn is_type(text: &str) -> bool {
    !text.is_empty() && text.split('-').all(|part| is_word(part, 3..=8))
}

pub fn is_variant(text: &str) -> bool {
    is_word(text, 5..=8) || is_word(text, 4..=4) && text.as_bytes()[0].is_ascii_digit()
}

pub fn is_script(text: &str) -> bool {
    text.len() == 4 && is_letters(text)
}

pub fn is_region(text: &str) -> bool {
    text.len() == 2 && is_letters(text)
        || text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn is_language(text: &str) -> bool {
    matches!(text.len(), 2 | 3 | 5..=8) && is_letters(text)
}

impl Tag {
    pub fn read(text: &str) -> Option<Self> {
        let all: Vec<&str> = text.split('-').collect();
        if all.iter().any(|part| !is_word(part, 1..=8)) {
            return None;
        }
        let mut parts = all.into_iter().peekable();
        let language = parts.next().filter(|part| is_language(part))?;
        let language = language.to_ascii_lowercase();
        let renamed = RENAMED.iter().find(|(old, _)| *old == language);
        let mut tag = Self {
            language: renamed.map_or(language, |(_, new)| (*new).into()),
            ..Self::default()
        };
        if let Some(script) = parts.next_if(|part| is_script(part)) {
            tag.script = capital(script);
        }
        if let Some(region) = parts.next_if(|part| is_region(part)) {
            tag.region = region.to_ascii_uppercase();
        }
        while let Some(variant) = parts.next_if(|part| is_variant(part)) {
            let variant = variant.to_ascii_lowercase();
            if tag.variants.contains(&variant) {
                return None;
            }
            tag.variants.push(variant);
        }
        tag.variants.sort();
        let mut seen = Vec::new();
        while let Some(mark) = parts.next() {
            let mark = mark.to_ascii_lowercase();
            if mark.len() != 1 || seen.contains(&mark) {
                return None;
            }
            let mut words: Vec<String> = Vec::new();
            while let Some(word) = parts.next_if(|part| mark == "x" || part.len() > 1) {
                words.push(word.to_ascii_lowercase());
            }
            if words.is_empty() {
                return None;
            }
            if mark == "u" {
                tag.read_keys(&words);
            } else {
                tag.others.push(format!("{mark}-{}", words.join("-")));
            }
            seen.push(mark);
        }
        tag.others
            .sort_by_key(|other| (other.starts_with("x-"), other.clone()));
        Some(tag)
    }

    fn read_keys(&mut self, words: &[String]) {
        let mut key: Option<(String, Vec<&str>)> = None;
        let mut all: Vec<(String, Vec<&str>)> = Vec::new();
        for word in words {
            if word.len() == 2 {
                all.extend(key.take());
                key = Some((word.clone(), Vec::new()));
            } else if let Some((_, values)) = &mut key {
                values.push(word);
            }
        }
        all.extend(key);
        for (key, values) in all {
            if self.key(&key).is_none() {
                let value = values.join("-");
                self.keys.push((
                    key,
                    if value == "true" {
                        String::new()
                    } else {
                        value
                    },
                ));
            }
        }
        self.keys.sort();
    }

    pub fn key(&self, name: &str) -> Option<&str> {
        let found = self.keys.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    pub fn set_key(&mut self, name: &str, value: &str) {
        self.keys.retain(|(key, _)| key != name);
        let value = if value == "true" { "" } else { value };
        self.keys.push((name.into(), value.to_ascii_lowercase()));
        self.keys.sort();
    }

    pub fn base(&self) -> String {
        let mut text = self.language.clone();
        let more = [&self.script, &self.region]
            .into_iter()
            .chain(&self.variants);
        for part in more.filter(|part| !part.is_empty()) {
            text.push('-');
            text.push_str(part);
        }
        text
    }

    pub fn text(&self) -> String {
        let mut text = self.base();
        let mut parts: Vec<String> = self.others.clone();
        if !self.keys.is_empty() {
            let mut keys = String::from("u");
            for part in self.keys.iter().flat_map(|(key, value)| [key, value]) {
                if !part.is_empty() {
                    keys.push('-');
                    keys.push_str(part);
                }
            }
            parts.push(keys);
        }
        parts.sort_by_key(|part| (part.starts_with("x-"), part.clone()));
        for part in parts {
            text.push('-');
            text.push_str(&part);
        }
        text
    }

    #[must_use]
    pub fn fuller(&self) -> Self {
        let mut tag = self.clone();
        let found = LIKELY
            .iter()
            .find(|(language, ..)| *language == tag.language);
        if let Some((_, script, region)) = found {
            if tag.script.is_empty() {
                let is_old = tag.language == "zh" && matches!(&*tag.region, "TW" | "HK" | "MO");
                tag.script = if is_old {
                    "Hant".into()
                } else {
                    (*script).into()
                };
            }
            if tag.region.is_empty() {
                let is_old = tag.language == "zh" && tag.script == "Hant";
                tag.region = if is_old {
                    "TW".into()
                } else {
                    (*region).into()
                };
            }
        }
        tag
    }

    #[must_use]
    pub fn shorter(&self) -> Self {
        let whole = self.fuller();
        let without = |script: bool, region: bool| {
            let mut tag = whole.clone();
            if script {
                tag.script.clear();
            }
            if region {
                tag.region.clear();
            }
            tag
        };
        for tag in [
            without(true, true),
            without(true, false),
            without(false, true),
        ] {
            if tag.fuller() == whole {
                return tag;
            }
        }
        whole
    }

    pub fn tongue(&self) -> Option<&'static Tongue> {
        let is_british = self.language == "en"
            && !matches!(&*self.region, "" | "US" | "CA" | "PH" | "PR" | "GU" | "VI");
        let name = if is_british { "en-GB" } else { &*self.language };
        TONGUES.iter().find(|tongue| tongue.tag == name)
    }

    pub fn is_backward(&self) -> bool {
        let full = self.fuller();
        matches!(&*full.script, "Arab" | "Hebr" | "Thaa" | "Syrc")
            || matches!(&*full.language, "fa" | "ur" | "yi" | "ps" | "sd" | "ug")
                && self.script.is_empty()
    }
}
