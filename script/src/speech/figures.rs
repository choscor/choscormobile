use super::tongues::{CURRENCIES, OWN_CURRENCIES, Tongue, UNITS};
use super::{Part, add};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Decimal,
    Percent,
    Currency,
    Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Standard,
    Scientific,
    Engineering,
    Compact,
}

#[derive(Clone, Debug)]
pub struct Figures {
    pub tongue: &'static Tongue,
    pub tag: String,
    pub style: Style,
    pub currency: String,
    pub currency_shown: &'static str,
    pub is_accounting: bool,
    pub unit: String,
    pub unit_shown: &'static str,
    pub notation: Notation,
    pub is_long: bool,
    pub signs: &'static str,
    pub grouping: &'static str,
    pub least_whole: usize,
    pub fraction: Option<(usize, usize)>,
    pub digits: Option<(usize, usize)>,
    pub priority: &'static str,
    pub rounding: &'static str,
    pub drops_zeros: bool,
    pub step: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Size {
    Number { digits: Vec<u8>, point: i32 },
    Endless,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Amount {
    pub is_negative: bool,
    pub size: Size,
}

const MOST_ZEROS: i32 = 400;

fn whole(size: usize) -> i32 {
    i32::try_from(size).unwrap_or(i32::MAX)
}

fn trimmed(digits: &mut Vec<u8>, point: &mut i32) {
    let zeros = digits.iter().take_while(|digit| **digit == b'0').count();
    digits.drain(..zeros);
    *point -= whole(zeros);
    while digits.last() == Some(&b'0') {
        digits.pop();
    }
    if digits.is_empty() {
        *point = 0;
    }
}

impl Amount {
    pub fn of(is_negative: bool, mut digits: Vec<u8>, mut point: i32) -> Self {
        trimmed(&mut digits, &mut point);
        Self {
            is_negative,
            size: Size::Number { digits, point },
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        let text = text.trim();
        let (is_negative, rest) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (number, power) = rest.split_once(['e', 'E']).unwrap_or((rest, "0"));
        let (before, after) = number.split_once('.').unwrap_or((number, ""));
        let digits: Vec<u8> = before.bytes().chain(after.bytes()).collect();
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let power: i32 = power.parse().ok()?;
        let point = whole(before.len()).checked_add(power)?;
        (point.abs() < 10_000).then(|| Self::of(is_negative, digits, point))
    }
}

fn rounded(digits: &mut Vec<u8>, point: &mut i32, places: i32, rounding: &str, is_negative: bool) {
    let kept = point.saturating_add(places);
    if kept >= whole(digits.len()) {
        return;
    }
    let tail = digits.split_off(usize::try_from(kept).unwrap_or(0));
    let half = if kept < 0 {
        Ordering::Less
    } else {
        let after = tail.iter().skip(1).any(|digit| *digit != b'0');
        tail[0].cmp(&b'5').then(if after {
            Ordering::Greater
        } else {
            Ordering::Equal
        })
    };
    let is_odd = digits.last().is_some_and(|digit| digit % 2 == 1);
    let goes_up = goes_up(rounding, half, is_negative, is_odd);
    if goes_up {
        if kept < 0 {
            digits.clear();
            *point = -places;
        }
        let mut place = digits.len();
        loop {
            if place == 0 {
                digits.insert(0, b'1');
                *point += 1;
                break;
            }
            place -= 1;
            if digits[place] == b'9' {
                digits[place] = b'0';
            } else {
                digits[place] += 1;
                break;
            }
        }
    }
    trimmed(digits, point);
}

fn goes_up(rounding: &str, half: Ordering, is_negative: bool, is_odd: bool) -> bool {
    match rounding {
        "ceil" => !is_negative,
        "floor" => is_negative,
        "expand" => true,
        "trunc" => false,
        "halfCeil" => half.is_gt() || half.is_eq() && !is_negative,
        "halfFloor" => half.is_gt() || half.is_eq() && is_negative,
        "halfTrunc" => half.is_gt(),
        "halfEven" => half.is_gt() || half.is_eq() && is_odd,
        _ => half.is_ge(),
    }
}

fn stepped(amount: (&mut Vec<u8>, &mut i32), places: i32, step: u32, goes_up: &GoesUp) {
    let (digits, point) = amount;
    let kept = usize::try_from(point.saturating_add(places)).unwrap_or(0);
    let has_more = digits.len() > kept || point.saturating_add(places) < 0 && !digits.is_empty();
    let mut left = 0;
    let mut all = Vec::with_capacity(kept);
    for place in 0..kept {
        let digit = digits.get(place).map_or(0, |digit| digit - b'0');
        left = left * 10 + u32::from(digit);
        all.push(b'0' + u8::try_from(left / step % 10).unwrap_or(0));
        left %= step;
    }
    if left > 0 || has_more {
        let tail = digits.get(kept..).unwrap_or(&[]);
        let more = match tail.first() {
            Some(b'5') if tail.len() == 1 && point.saturating_add(places) >= 0 => 2,
            Some(b'5'..) if point.saturating_add(places) >= 0 => 3,
            Some(_) => 1,
            None => 0,
        };
        let half = (left * 4 + more).cmp(&(step * 2));
        let is_odd = all.last().is_some_and(|digit| digit % 2 == 1);
        if goes_up(half, is_odd) {
            let nine = all.iter().rposition(|digit| *digit != b'9');
            let from = nine.map_or(0, |place| place + 1);
            all[from..].fill(b'0');
            match nine {
                Some(place) => all[place] += 1,
                None => all.insert(0, b'1'),
            }
        }
    }
    let mut more = 0;
    for digit in all.iter_mut().rev() {
        more += u32::from(*digit - b'0') * step;
        *digit = b'0' + u8::try_from(more % 10).unwrap_or(0);
        more /= 10;
    }
    while more > 0 {
        all.insert(0, b'0' + u8::try_from(more % 10).unwrap_or(0));
        more /= 10;
    }
    *point = whole(all.len()) - places;
    *digits = all;
    trimmed(digits, point);
}

type GoesUp<'a> = dyn Fn(Ordering, bool) -> bool + 'a;

pub fn symbol(tongue: &Tongue, code: &str, shown: &str) -> String {
    if matches!(shown, "code" | "name") {
        return code.into();
    }
    if code == "USD" {
        let is_narrow = shown == "narrowSymbol";
        return (if is_narrow { "$" } else { tongue.dollar }).into();
    }
    let own = OWN_CURRENCIES
        .iter()
        .find(|(tag, known, _)| *tag == tongue.tag && *known == code);
    if let Some((_, _, symbol)) = own {
        return (*symbol).into();
    }
    let known = CURRENCIES.iter().find(|(known, ..)| *known == code);
    known
        .map_or(code, |(_, plain, narrow)| {
            if shown == "narrowSymbol" {
                narrow
            } else {
                plain
            }
        })
        .into()
}

pub fn currency_places(code: &str) -> usize {
    match code {
        "JPY" | "KRW" | "VND" | "CLP" | "ISK" | "PYG" | "UGX" | "XAF" | "XOF" | "XPF" | "BIF"
        | "DJF" | "GNF" | "KMF" | "RWF" | "VUV" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

pub fn is_unit(name: &str) -> bool {
    let known = |name: &str| UNITS.iter().any(|(known, _)| *known == name);
    known(name)
        || name
            .split_once("-per-")
            .is_some_and(|(one, two)| known(one) && known(two))
}

fn unit_words(name: &str, shown: &str, is_one: bool) -> String {
    let short = |name: &str| {
        let found = UNITS.iter().find(|(known, _)| *known == name);
        found.map_or("", |(_, short)| *short)
    };
    let long = |name: &str, is_one: bool| {
        let name = name.replace('-', " ");
        match &*name {
            "foot" if !is_one => "feet".into(),
            "inch" if !is_one => "inches".into(),
            "celsius" | "fahrenheit" => {
                format!("degree{} {}", if is_one { "" } else { "s" }, capital(&name))
            }
            "percent" => name,
            _ if is_one => name,
            _ => format!("{name}s"),
        }
    };
    let many = |name: &str| {
        let is_time = ["day", "month", "week", "year"].contains(&name);
        if is_time && !is_one { "s" } else { "" }
    };
    if let Some((one, two)) = name.split_once("-per-") {
        return if shown == "long" {
            format!(" {} per {}", long(one, is_one), long(two, true))
        } else {
            let two = match two {
                "hour" => "h",
                "second" => "s",
                other => short(other).trim_start(),
            };
            let one = format!("{}{}", short(one), many(one));
            let one = if shown == "narrow" {
                one.trim_start()
            } else {
                &one
            };
            format!("{one}/{two}")
        };
    }
    match shown {
        "long" => format!(" {}", long(name, is_one)),
        "narrow" => match name {
            "day" | "hour" | "minute" | "second" | "week" | "year" => {
                name.chars().take(1).collect()
            }
            "celsius" => "°C".into(),
            _ => short(name).trim_start().into(),
        },
        _ => format!("{}{}", short(name), many(name)),
    }
}

fn apart(words: &str) -> (&str, &str) {
    let start = words.find(|letter: char| !letter.is_whitespace());
    words.split_at(start.unwrap_or(0))
}

fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

struct Shaped {
    digits: Vec<u8>,
    point: i32,
    least: usize,
    power: i32,
    scale: &'static str,
}

impl Figures {
    pub const fn plain(tongue: &'static Tongue, tag: String) -> Self {
        Self {
            tongue,
            tag,
            style: Style::Decimal,
            currency: String::new(),
            currency_shown: "symbol",
            is_accounting: false,
            unit: String::new(),
            unit_shown: "short",
            notation: Notation::Standard,
            is_long: false,
            signs: "auto",
            grouping: "auto",
            least_whole: 1,
            fraction: Some((0, 3)),
            digits: None,
            priority: "auto",
            rounding: "halfExpand",
            drops_zeros: false,
            step: 1,
        }
    }

    fn round(&self, digits: &mut Vec<u8>, point: &mut i32, is_negative: bool) -> usize {
        let by_digits = self
            .digits
            .map(|(least, most)| (least, whole(most) - *point));
        let by_places = self.fraction.map(|(least, most)| (least, whole(most)));
        let uses_digits = match (by_digits, by_places) {
            (Some(_), None) => true,
            (Some((_, one)), Some((_, two))) => match self.priority {
                "morePrecision" => one > two,
                "lessPrecision" => one <= two,
                _ => true,
            },
            _ => false,
        };
        let places = if uses_digits { by_digits } else { by_places };
        let (least, most) = places.unwrap_or((0, 0));
        if self.step > 1 {
            let goes_up = |half, is_odd| goes_up(self.rounding, half, is_negative, is_odd);
            stepped((digits, point), most, self.step, &goes_up);
        } else {
            rounded(digits, point, most, self.rounding, is_negative);
        }
        let least = if uses_digits {
            let before = if digits.is_empty() { 1 } else { *point };
            usize::try_from(whole(least) - before).unwrap_or(0)
        } else {
            least
        };
        if self.drops_zeros && whole(digits.len()) <= *point {
            0
        } else {
            least
        }
    }

    fn shaped(&self, amount: &Amount) -> Shaped {
        let Size::Number { digits, point } = &amount.size else {
            return Shaped {
                digits: Vec::new(),
                point: 0,
                least: 0,
                power: 0,
                scale: "",
            };
        };
        let mut start = *point;
        if self.style == Style::Percent && !digits.is_empty() {
            start += 2;
        }
        let power_of = |point: i32| -> (i32, &'static str) {
            let size = point - 1;
            match self.notation {
                _ if digits.is_empty() => (0, ""),
                Notation::Standard => (0, ""),
                Notation::Scientific => (size, ""),
                Notation::Engineering => (size.div_euclid(3) * 3, ""),
                Notation::Compact => {
                    let found = self.tongue.scales.iter().find(|scale| scale.0 <= size);
                    match found {
                        Some((_, "", _)) if !self.is_long => (0, ""),
                        Some((power, short, long)) => {
                            (*power, if self.is_long { long } else { short })
                        }
                        None => (0, ""),
                    }
                }
            }
        };
        let (mut power, mut scale) = power_of(start);
        loop {
            let mut kept = digits.clone();
            let mut point = start - power;
            let least = self.round(&mut kept, &mut point, amount.is_negative);
            let (next, name) = power_of(point + power);
            if next <= power || kept.is_empty() {
                return Shaped {
                    digits: kept,
                    point,
                    least,
                    power,
                    scale,
                };
            }
            (power, scale) = (next, name);
        }
    }

    fn write(&self, shaped: &Shaped, parts: &mut Vec<Part>) {
        let Shaped {
            digits,
            point,
            least,
            power,
            ..
        } = shaped;
        let point = (*point).clamp(-MOST_ZEROS, MOST_ZEROS);
        let digit = |place: i32| {
            let found = usize::try_from(place)
                .ok()
                .and_then(|place| digits.get(place));
            found.map_or('0', |digit| char::from(*digit))
        };
        let count = point.max(whole(self.least_whole));
        let letters: String = (point - count..point).map(digit).collect();
        let late = match self.grouping {
            "min2" => true,
            "auto" if self.notation == Notation::Compact => true,
            "always" => false,
            _ => self.tongue.groups_late,
        };
        let size = letters.len();
        if self.grouping == "false" || size < if late { 5 } else { 4 } {
            add(parts, "integer", &letters);
        } else {
            let first = (size - 1) % 3 + 1;
            let (start, mut rest) = letters.split_at(first);
            add(parts, "integer", start);
            while let Some((three, more)) = rest.split_at_checked(3) {
                add(parts, "group", self.tongue.group);
                add(parts, "integer", three);
                rest = more;
            }
        }
        let places = (whole(digits.len()) - point).max(whole(*least)).max(0);
        if places > 0 {
            add(parts, "decimal", self.tongue.point);
            let letters: String = (point..point + places).map(digit).collect();
            add(parts, "fraction", &letters);
        }
        if matches!(self.notation, Notation::Scientific | Notation::Engineering) {
            add(parts, "exponentSeparator", "E");
            if *power < 0 {
                add(parts, "exponentMinusSign", "-");
            }
            add(parts, "exponentInteger", &format!("{}", power.abs()));
        }
    }

    pub fn say(&self, amount: &Amount) -> Vec<Part> {
        let shaped = self.shaped(amount);
        let mut number = Vec::new();
        match amount.size {
            Size::Unknown => add(&mut number, "nan", "NaN"),
            Size::Endless => add(&mut number, "infinity", "∞"),
            Size::Number { .. } => self.write(&shaped, &mut number),
        }
        if !shaped.scale.is_empty() {
            let (gap, name) = apart(shaped.scale);
            add(&mut number, "literal", gap);
            add(&mut number, "compact", name);
        }
        let is_zero = amount.size == Size::Unknown
            || matches!(amount.size, Size::Number { .. }) && shaped.digits.is_empty();
        let sign = match self.signs {
            "never" => "",
            "exceptZero" | "negative" if is_zero => "",
            "always" | "exceptZero" if !amount.is_negative => "+",
            _ if amount.is_negative => "-",
            _ => "",
        };
        let sign_kind = if sign == "+" { "plusSign" } else { "minusSign" };
        let mut parts = Vec::new();
        let is_wrapped = self.is_accounting
            && self.style == Style::Currency
            && sign == "-"
            && !self.tongue.money_last;
        if is_wrapped {
            add(&mut parts, "literal", "(");
        } else {
            add(&mut parts, sign_kind, sign);
        }
        match self.style {
            Style::Decimal => parts.append(&mut number),
            Style::Percent => {
                parts.append(&mut number);
                let (gap, name) = apart(self.tongue.percent);
                add(&mut parts, "literal", gap);
                add(&mut parts, "percentSign", name);
            }
            Style::Currency => {
                let name = symbol(self.tongue, &self.currency, self.currency_shown);
                let gap = self.tongue.money_gap;
                if self.tongue.money_last || self.currency_shown == "name" {
                    parts.append(&mut number);
                    let gap = if self.currency_shown == "name" {
                        " "
                    } else {
                        gap
                    };
                    add(&mut parts, "literal", gap);
                    add(&mut parts, "currency", &name);
                } else {
                    let needs_gap = name.ends_with(|letter: char| letter.is_ascii_alphabetic());
                    add(&mut parts, "currency", &name);
                    let gap = if needs_gap { "\u{A0}" } else { gap };
                    add(&mut parts, "literal", gap);
                    parts.append(&mut number);
                }
            }
            Style::Unit => {
                parts.append(&mut number);
                let is_one = shaped.digits == b"1" && shaped.point == 1 && shaped.least == 0;
                let words = unit_words(&self.unit, self.unit_shown, is_one);
                let (gap, name) = apart(&words);
                add(&mut parts, "literal", gap);
                add(&mut parts, "unit", name);
            }
        }
        if is_wrapped {
            add(&mut parts, "literal", ")");
        }
        parts
    }

    pub fn plural(&self, amount: &Amount, is_order: bool) -> &'static str {
        let shaped = self.shaped(amount);
        if !matches!(amount.size, Size::Number { .. }) {
            return "other";
        }
        let language = self.tongue.tag.get(..2).unwrap_or("en");
        let places = (whole(shaped.digits.len()) - shaped.point).max(whole(shaped.least));
        let has_part = places > 0;
        let digit = |place: i32| {
            let found = usize::try_from(shaped.point - place).ok();
            found
                .and_then(|place| shaped.digits.get(place))
                .map_or(0, |digit| digit - b'0')
        };
        let is_small = shaped.point <= 1;
        let (last, tens) = (digit(1), digit(2));
        if is_order {
            return match (language, last) {
                ("en", _) if has_part || tens == 1 => "other",
                ("en", 1) => "one",
                ("en", 2) => "two",
                ("en", 3) => "few",
                ("fr" | "vi", 1) if is_small && !has_part => "one",
                ("it", 8) if is_small && !has_part => "many",
                _ => "other",
            };
        }
        match language {
            "fr" | "pt" if is_small && last <= 1 => "one",
            "es" if is_small && shaped.digits == b"1" && last == 1 => "one",
            "en" | "de" | "it" if is_small && last == 1 && !has_part => "one",
            _ => "other",
        }
    }
}
