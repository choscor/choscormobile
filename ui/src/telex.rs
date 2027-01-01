use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

const VOWELS: [(char, Hat, &str); 12] = [
    ('a', Hat::None, "aàáảãạ"),
    ('a', Hat::Breve, "ăằắẳẵặ"),
    ('a', Hat::Roof, "âầấẩẫậ"),
    ('e', Hat::None, "eèéẻẽẹ"),
    ('e', Hat::Roof, "êềếểễệ"),
    ('i', Hat::None, "iìíỉĩị"),
    ('o', Hat::None, "oòóỏõọ"),
    ('o', Hat::Roof, "ôồốổỗộ"),
    ('o', Hat::Horn, "ơờớởỡợ"),
    ('u', Hat::None, "uùúủũụ"),
    ('u', Hat::Horn, "ưừứửữự"),
    ('y', Hat::None, "yỳýỷỹỵ"),
];
const ENDINGS: [&str; 9] = ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
const STARTS: [&str; 27] = [
    "", "b", "c", "ch", "d", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh",
    "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];
const TONES: [char; 6] = ['z', 'f', 's', 'r', 'x', 'j'];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hat {
    None,
    Breve,
    Roof,
    Horn,
    Bar,
}

#[derive(Clone, Copy)]
struct Letter {
    base: char,
    hat: Hat,
    tone: usize,
    is_large: bool,
}

impl Letter {
    fn read(shown: char) -> Self {
        let small = shown.to_lowercase().next().unwrap_or(shown);
        let (base, hat, tone) = VOWELS
            .iter()
            .find_map(|&(base, hat, tones)| {
                let tone = tones.chars().position(|known| known == small)?;
                Some((base, hat, tone))
            })
            .unwrap_or(match small {
                'đ' => ('d', Hat::Bar, 0),
                _ => (small, Hat::None, 0),
            });
        Self {
            base,
            hat,
            tone,
            is_large: shown != small,
        }
    }

    fn shown(self) -> char {
        let small = if self.hat == Hat::Bar {
            'đ'
        } else {
            VOWELS
                .iter()
                .find(|&&(base, hat, _)| base == self.base && hat == self.hat)
                .and_then(|(_, _, tones)| tones.chars().nth(self.tone))
                .unwrap_or(self.base)
        };
        if self.is_large {
            small.to_uppercase().next().unwrap_or(small)
        } else {
            small
        }
    }

    const fn is_vowel(self) -> bool {
        matches!(self.base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }
}

pub fn word_start(before: &str) -> usize {
    before
        .char_indices()
        .rev()
        .take_while(|(_, letter)| letter.is_alphabetic())
        .last()
        .map_or(before.len(), |(place, _)| place)
}

pub fn typed(word: &str, key: char) -> String {
    let mut letters: Vec<Letter> = word.chars().map(Letter::read).collect();
    let small = key.to_ascii_lowercase();
    let is_used = match small {
        'z' | 'f' | 's' | 'r' | 'x' | 'j' => set_tone(&mut letters, small),
        'a' | 'e' | 'o' => set_roof(&mut letters, small),
        'w' => set_horn(&mut letters, key),
        'd' => set_bar(&mut letters),
        _ => false,
    };
    if !is_used {
        letters.push(Letter::read(key));
        settle_tone(&mut letters);
    }
    letters.into_iter().map(Letter::shown).collect()
}

fn bases(letters: &[Letter]) -> String {
    letters.iter().map(|letter| letter.base).collect()
}

fn nucleus(letters: &[Letter]) -> Option<Range<usize>> {
    let mut start = letters.iter().position(|letter| letter.is_vowel())?;
    let next_is_vowel = letters.get(start + 1).is_some_and(|next| next.is_vowel());
    let joined = match letters.get(..start)? {
        [q] => {
            (q.base == 'q' && letters[start].base == 'u')
                || (q.base == 'g' && letters[start].base == 'i')
        }
        _ => false,
    };
    if joined && next_is_vowel {
        start += 1;
    }
    if !STARTS.contains(&bases(letters.get(..start)?).as_str()) {
        return None;
    }
    let rest = letters.get(start..)?;
    let length = rest
        .iter()
        .position(|letter| !letter.is_vowel())
        .unwrap_or(rest.len());
    let ending = bases(rest.get(length..)?);
    (length <= 3 && ENDINGS.contains(&ending.as_str())).then_some(start..start + length)
}

fn tone_place(letters: &[Letter]) -> Option<usize> {
    let vowels = nucleus(letters)?;
    let marked = vowels
        .clone()
        .rev()
        .find(|&place| letters.get(place).is_some_and(|one| one.hat != Hat::None));
    let is_open = vowels.end == letters.len();
    Some(marked.unwrap_or(match vowels.len() {
        1 => vowels.start,
        2 if is_open => vowels.start,
        3 if is_open => vowels.start + 1,
        _ => vowels.end - 1,
    }))
}

fn settle_tone(letters: &mut [Letter]) {
    let tone = letters.iter().map(|letter| letter.tone).max().unwrap_or(0);
    if let (Some(place), true) = (tone_place(letters), tone > 0) {
        for (at, letter) in letters.iter_mut().enumerate() {
            letter.tone = if at == place { tone } else { 0 };
        }
    }
}

fn set_tone(letters: &mut [Letter], key: char) -> bool {
    let Some(place) = tone_place(letters) else {
        return false;
    };
    let tone = TONES.iter().position(|&known| known == key).unwrap_or(0);
    let before = letters.iter().map(|letter| letter.tone).max().unwrap_or(0);
    for letter in letters.iter_mut() {
        letter.tone = 0;
    }
    if before == tone {
        return false;
    }
    if let Some(letter) = letters.get_mut(place) {
        letter.tone = tone;
    }
    true
}

fn set_roof(letters: &mut [Letter], key: char) -> bool {
    let Some(vowels) = nucleus(letters) else {
        return false;
    };
    let found = letters
        .get_mut(vowels)
        .and_then(|vowels| vowels.iter_mut().rev().find(|letter| letter.base == key));
    let Some(letter) = found else {
        return false;
    };
    let is_new = letter.hat != Hat::Roof;
    letter.hat = if is_new { Hat::Roof } else { Hat::None };
    settle_tone(letters);
    is_new
}

fn set_horn(letters: &mut Vec<Letter>, key: char) -> bool {
    let Some(vowels) = nucleus(letters) else {
        let fits = STARTS.contains(&bases(letters).as_str());
        if fits {
            letters.push(Letter {
                base: 'u',
                hat: Hat::Horn,
                tone: 0,
                is_large: key.is_ascii_uppercase(),
            });
        }
        return fits;
    };
    let cluster = bases(letters.get(vowels.clone()).unwrap_or_default());
    let wanted: &[(usize, Hat)] = match cluster.as_str() {
        "uo" | "uou" | "uoi" => &[(0, Hat::Horn), (1, Hat::Horn)],
        "u" | "ua" | "ui" | "uu" | "o" | "oi" => &[(0, Hat::Horn)],
        "a" | "au" | "ai" | "ay" => &[(0, Hat::Breve)],
        "oa" => &[(1, Hat::Breve)],
        _ => return false,
    };
    let is_done = wanted.iter().all(|&(place, hat)| {
        letters
            .get(vowels.start + place)
            .is_some_and(|letter| letter.hat == hat)
    });
    if let ([only], true) = (letters.as_mut_slice(), is_done)
        && only.base == 'u'
    {
        letters.clear();
        return false;
    }
    for &(place, hat) in wanted {
        if let Some(letter) = letters.get_mut(vowels.start + place) {
            letter.hat = if is_done { Hat::None } else { hat };
        }
    }
    settle_tone(letters);
    !is_done
}

fn set_bar(letters: &mut [Letter]) -> bool {
    let [first, rest @ ..] = letters else {
        return false;
    };
    let fits = rest.is_empty() || nucleus(rest).is_some_and(|vowels| vowels.start == 0);
    if first.base != 'd' || !fits {
        return false;
    }
    let is_new = first.hat != Hat::Bar;
    first.hat = if is_new { Hat::Bar } else { Hat::None };
    is_new
}

#[cfg(test)]
mod tests {
    use super::{typed, word_start};
    use alloc::string::String;

    fn write(keys: &str) -> String {
        let mut text = String::new();
        for key in keys.chars() {
            let start = word_start(&text);
            let word = typed(text.get(start..).unwrap_or_default(), key);
            text.truncate(start);
            text.push_str(&word);
        }
        text
    }

    #[test]
    fn writes_vietnamese() {
        for (keys, words) in [
            ("Vieejt Nam", "Việt Nam"),
            ("ddaats nuwowcs", "đất nước"),
            ("dduwowngf phoos", "đường phố"),
            ("nguwowif nguowif", "người người"),
            ("hoaf hoanf hoafn", "hòa hoàn hoàn"),
            ("thuys khuyur khuyeen", "thúy khuỷu khuyên"),
            ("quas quys quoocs", "quá quý quốc"),
            ("gif giaf giuwowngf", "gì già giường"),
            ("muaw hoaw quaw wngs", "mưa hoă quă ứng"),
            ("tieengs Vieetj", "tiếng Việt"),
            ("DDAWNGJ Trumj", "ĐẶNG Trụm"),
            ("nghieeng nghieengx ngoaif", "nghiêng nghiễng ngoài"),
            ("khoong dduowcj dund", "không được đun"),
            ("as af ar ax aj asz", "á à ả ã ạ a"),
        ] {
            assert_eq!(write(keys), words, "{keys}");
        }
    }

    #[test]
    fn typing_a_mark_twice_takes_it_back() {
        for (keys, words) in [
            ("ass aaa", "as aa"),
            ("aww ddd", "aw dd"),
            ("oww eee", "ow ee"),
            ("www", "ww"),
        ] {
            assert_eq!(write(keys), words, "{keys}");
        }
    }

    #[test]
    fn other_words_stay_as_typed() {
        for words in [
            "Android", "hello", "class", "123", "Zalo", "Facebook", "http", "fix", "flow",
        ] {
            assert_eq!(write(words), words);
        }
    }
}
