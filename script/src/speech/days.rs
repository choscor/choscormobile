use super::tongues::{Tongue, place_in};
use super::{Part, add};
use crate::library::dates;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Never,
    Europe,
    America,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Own,
    Fixed(i32),
    Known(usize),
}

pub const ZONES: &[(&str, i32, Turn)] = &[
    ("UTC", 0, Turn::Never),
    ("Asia/Ho_Chi_Minh", 420, Turn::Never),
    ("Asia/Bangkok", 420, Turn::Never),
    ("Asia/Jakarta", 420, Turn::Never),
    ("Asia/Singapore", 480, Turn::Never),
    ("Asia/Shanghai", 480, Turn::Never),
    ("Asia/Hong_Kong", 480, Turn::Never),
    ("Asia/Taipei", 480, Turn::Never),
    ("Asia/Manila", 480, Turn::Never),
    ("Asia/Kuala_Lumpur", 480, Turn::Never),
    ("Asia/Tokyo", 540, Turn::Never),
    ("Asia/Seoul", 540, Turn::Never),
    ("Asia/Kolkata", 330, Turn::Never),
    ("Asia/Dubai", 240, Turn::Never),
    ("Asia/Riyadh", 180, Turn::Never),
    ("Australia/Brisbane", 600, Turn::Never),
    ("Europe/London", 0, Turn::Europe),
    ("Europe/Dublin", 0, Turn::Europe),
    ("Europe/Lisbon", 0, Turn::Europe),
    ("Europe/Paris", 60, Turn::Europe),
    ("Europe/Berlin", 60, Turn::Europe),
    ("Europe/Madrid", 60, Turn::Europe),
    ("Europe/Rome", 60, Turn::Europe),
    ("Europe/Amsterdam", 60, Turn::Europe),
    ("Europe/Brussels", 60, Turn::Europe),
    ("Europe/Vienna", 60, Turn::Europe),
    ("Europe/Zurich", 60, Turn::Europe),
    ("Europe/Stockholm", 60, Turn::Europe),
    ("Europe/Prague", 60, Turn::Europe),
    ("Europe/Warsaw", 60, Turn::Europe),
    ("Europe/Athens", 120, Turn::Europe),
    ("Europe/Helsinki", 120, Turn::Europe),
    ("Europe/Kiev", 120, Turn::Europe),
    ("Europe/Istanbul", 180, Turn::Never),
    ("Europe/Moscow", 180, Turn::Never),
    ("America/New_York", -300, Turn::America),
    ("America/Toronto", -300, Turn::America),
    ("America/Chicago", -360, Turn::America),
    ("America/Denver", -420, Turn::America),
    ("America/Phoenix", -420, Turn::Never),
    ("America/Los_Angeles", -480, Turn::America),
    ("America/Vancouver", -480, Turn::America),
    ("America/Sao_Paulo", -180, Turn::Never),
    ("Pacific/Honolulu", -600, Turn::Never),
];

const SAME: &[(&str, &str)] = &[
    ("Asia/Saigon", "Asia/Ho_Chi_Minh"),
    ("Asia/Calcutta", "Asia/Kolkata"),
    ("Europe/Kyiv", "Europe/Kiev"),
    ("GMT", "UTC"),
    ("Etc/UTC", "UTC"),
    ("Etc/GMT", "UTC"),
    ("Etc/GMT0", "UTC"),
    ("US/Eastern", "America/New_York"),
    ("US/Pacific", "America/Los_Angeles"),
];

const HOUR: f64 = 3_600_000.0;

fn sunday(year: f64, month: f64, from: f64) -> f64 {
    let day = dates::day_of(year, month) + from - 1.0;
    let week = dates::week_day(day * 24.0 * HOUR);
    (day + if week == 0.0 { 0.0 } else { 7.0 - week }) * 24.0 * HOUR
}

fn turned(turn: Turn, minutes: i32, time: f64) -> i32 {
    let year = dates::fields(time)[0];
    let own = f64::from(minutes) * 60_000.0;
    let (start, end) = match turn {
        Turn::Never => return minutes,
        Turn::Europe => (
            sunday(year, 2.0, 25.0) + HOUR,
            sunday(year, 9.0, 25.0) + HOUR,
        ),
        Turn::America => (
            sunday(year, 2.0, 8.0) + 2.0 * HOUR - own,
            sunday(year, 10.0, 1.0) + HOUR - own,
        ),
    };
    minutes + if (start..end).contains(&time) { 60 } else { 0 }
}

impl Zone {
    pub fn named(name: &str) -> Option<Self> {
        let known = |name: &str| {
            ZONES
                .iter()
                .position(|(known, ..)| known.eq_ignore_ascii_case(name))
        };
        let same = SAME.iter().find(|(old, _)| old.eq_ignore_ascii_case(name));
        let name = same.map_or(name, |(_, new)| new);
        if let Some(place) = known(name) {
            return Some(Self::Known(place));
        }
        if let Some(hours) = name.strip_prefix("Etc/GMT") {
            let hours: i32 = hours.parse().ok()?;
            return (-14..=12)
                .contains(&hours)
                .then_some(Self::Fixed(hours * -60));
        }
        let sign = match name.as_bytes().first()? {
            b'+' => 1,
            b'-' => -1,
            _ => return None,
        };
        let digits: String = name.get(1..)?.split(':').collect();
        let is_plain = digits.bytes().all(|byte| byte.is_ascii_digit())
            && (name.len() == digits.len() + 1 || name.len() == 6 && name.as_bytes()[3] == b':');
        if !is_plain || !matches!(digits.len(), 2 | 4) {
            return None;
        }
        let (hours, minutes) = digits.split_at_checked(2)?;
        let hours: i32 = hours.parse().ok()?;
        let minutes: i32 = if minutes.is_empty() {
            0
        } else {
            minutes.parse().ok()?
        };
        (hours < 24 && minutes < 60).then_some(Self::Fixed(sign * (hours * 60 + minutes)))
    }

    pub fn minutes(self, time: f64, own: i32) -> i32 {
        match self {
            Self::Own => own,
            Self::Fixed(minutes) => minutes,
            Self::Known(place) => {
                let (_, minutes, turn) = ZONES[place];
                turned(turn, minutes, time)
            }
        }
    }

    pub fn name(self, own: i32) -> String {
        let minutes = match self {
            Self::Known(place) => return ZONES[place].0.into(),
            Self::Own => {
                let found = ZONES.iter().find(|(_, minutes, _)| *minutes == own);
                return found.map_or_else(|| offset_text(own), |(name, ..)| (*name).into());
            }
            Self::Fixed(minutes) => minutes,
        };
        offset_text(minutes)
    }
}

fn offset_text(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let size = minutes.abs();
    format!("{sign}{:02}:{:02}", size / 60, size % 60)
}

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub weekday: &'static str,
    pub era: &'static str,
    pub year: &'static str,
    pub month: &'static str,
    pub day: &'static str,
    pub period: &'static str,
    pub hour: &'static str,
    pub minute: &'static str,
    pub second: &'static str,
    pub parts: usize,
    pub zone: &'static str,
}

#[derive(Clone, Debug)]
pub struct Days {
    pub tongue: &'static Tongue,
    pub tag: String,
    pub zone: Zone,
    pub shape: Shape,
    pub date_style: &'static str,
    pub time_style: &'static str,
    pub cycle: &'static str,
}

impl Days {
    pub fn styled(&mut self) {
        let tongue = self.tongue;
        let shape = &mut self.shape;
        let is_digits =
            self.date_style == "short" || self.date_style == "medium" && tongue.middle_is_digits;
        match self.date_style {
            "" => {}
            "short" if tongue.short_year => shape.year = "2-digit",
            _ => shape.year = "numeric",
        }
        if !self.date_style.is_empty() {
            shape.day = "numeric";
            shape.month = match self.date_style {
                _ if is_digits => "numeric",
                "medium" => "short",
                _ => "long",
            };
            let is_padded = tongue.pads_day || matches!(tongue.tag, "de" | "vi" | "id");
            if is_digits && is_padded {
                (shape.day, shape.month) = ("2-digit", "2-digit");
            }
        }
        if self.date_style == "full" {
            shape.weekday = "long";
        }
        if !self.time_style.is_empty() {
            (shape.hour, shape.minute) = ("numeric", "2-digit");
            if self.time_style != "short" {
                shape.second = "2-digit";
            }
            if matches!(self.time_style, "full" | "long") {
                shape.zone = if self.time_style == "full" {
                    "long"
                } else {
                    "short"
                };
            }
        }
    }

    fn month_text(&self, month: f64, is_alone: bool, is_padded: bool) -> String {
        let Self { tongue, shape, .. } = self;
        let place = crate::numbers::to_usize(month);
        match shape.month {
            "long" if is_alone && !tongue.alone.is_empty() => place_in(tongue.alone, place).into(),
            "long" => place_in(tongue.months, place).into(),
            "short" if is_alone && tongue.short_months.starts_with("1|") => {
                place_in(tongue.alone, place).into()
            }
            "short" => place_in(tongue.short_months, place).into(),
            "narrow"
                if tongue
                    .months
                    .starts_with(|first: char| first.is_ascii_uppercase()) =>
            {
                place_in(tongue.months, place).chars().take(1).collect()
            }
            kind if is_padded || kind == "2-digit" => format!("{:02}", month + 1.0),
            _ => format!("{}", month + 1.0),
        }
    }

    fn year_text(&self, year: f64) -> String {
        let shape = &self.shape;
        let shown_year = if year <= 0.0 && !shape.era.is_empty() {
            1.0 - year
        } else {
            year
        };
        if shape.year == "2-digit" {
            let last = crate::numbers::to_usize(shown_year.abs()) % 100;
            format!("{last:02}")
        } else {
            format!("{shown_year}")
        }
    }

    fn date(&self, fields: &[f64; 7], week: usize, parts: &mut Vec<Part>) {
        let Self { tongue, shape, .. } = self;
        let [year, month, day, ..] = *fields;
        let has = (
            !shape.year.is_empty(),
            !shape.month.is_empty(),
            !shape.day.is_empty(),
        );
        let is_word = matches!(shape.month, "long" | "short" | "narrow");
        let patterns = match shape.month {
            "long" | "narrow" => tongue.long,
            "short" => tongue.short,
            _ => tongue.digits,
        };
        let pattern = match has {
            (true, true, true) => patterns[0],
            (false, true, true) => patterns[1],
            (true, true, false) => patterns[2],
            (true, false, false) => "1",
            (false, true, false) => "2",
            (false, false, true) => "3",
            (true, false, true) => "1 3",
            (false, false, false) => "",
        };
        let pads = tongue.pads_day && !is_word && has.1 && has.2;
        let day_text = if shape.day == "2-digit" || pads {
            format!("{day:02}")
        } else {
            format!("{day}")
        };
        let month_text = self.month_text(month, pattern == "2", pads);
        let year_text = self.year_text(year);
        let week_text = match shape.weekday {
            "" => "",
            "long" => place_in(tongue.week, week),
            _ => place_in(tongue.short_week, week),
        };
        let week_text: String = if shape.weekday == "narrow" && tongue.short_week.is_ascii() {
            week_text.chars().take(1).collect()
        } else {
            week_text.into()
        };
        let mut date = Vec::new();
        for letter in pattern.chars() {
            match letter {
                '1' => add(&mut date, "year", &year_text),
                '2' => add(&mut date, "month", &month_text),
                '3' => add(&mut date, "day", &day_text),
                letter => add(&mut date, "literal", letter.encode_utf8(&mut [0; 4])),
            }
        }
        if !shape.era.is_empty() {
            let name = match (shape.era, year <= 0.0) {
                ("long", true) => "Before Christ",
                ("long", false) => "Anno Domini",
                ("narrow", true) => "B",
                ("narrow", false) => "A",
                (_, true) => "BC",
                _ => "AD",
            };
            if !date.is_empty() {
                add(&mut date, "literal", " ");
            }
            add(&mut date, "era", name);
        }
        if week_text.is_empty() {
            parts.append(&mut date);
            return;
        }
        if date.is_empty() {
            add(parts, "weekday", &week_text);
            return;
        }
        let is_glued = tongue.with_week == "04" && shape.weekday != "long";
        for letter in tongue.with_week.chars() {
            match letter {
                '0' => {
                    for (kind, text) in &date {
                        add(parts, kind, text);
                    }
                }
                '4' if is_glued => {
                    add(parts, "literal", "(");
                    add(parts, "weekday", &week_text);
                    add(parts, "literal", ")");
                }
                '4' => add(parts, "weekday", &week_text),
                letter => add(parts, "literal", letter.encode_utf8(&mut [0; 4])),
            }
        }
    }

    fn time(&self, fields: &[f64; 7], minutes: i32, parts: &mut Vec<Part>) {
        let Self { tongue, shape, .. } = self;
        let [_, _, _, hour, minute, second, part] = *fields;
        let is_half = matches!(self.cycle, "h11" | "h12");
        let half = tongue.halves[usize::from(hour >= 12.0)];
        let shown = match self.cycle {
            "h12" if hour % 12.0 == 0.0 => 12.0,
            "h11" | "h12" => hour % 12.0,
            "h24" if hour == 0.0 => 24.0,
            _ => hour,
        };
        let has_hour = !shape.hour.is_empty();
        if has_hour && is_half && tongue.half_first {
            add(parts, "dayPeriod", half);
            add(parts, "literal", if tongue.tag == "ko" { " " } else { "" });
        }
        let mut is_first = true;
        let mut piece = |kind: &'static str, value: f64, is_padded: bool| {
            if !core::mem::take(&mut is_first) {
                add(parts, "literal", tongue.colon);
            }
            let text = if is_padded {
                format!("{value:02}")
            } else {
                format!("{value}")
            };
            add(parts, kind, &text);
        };
        let others = !shape.minute.is_empty() && !shape.second.is_empty();
        if has_hour {
            let is_padded = shape.hour == "2-digit" || !is_half && tongue.pads_hour;
            piece("hour", shown, is_padded);
        }
        if !shape.minute.is_empty() {
            piece("minute", minute, has_hour || others);
        }
        if !shape.second.is_empty() {
            piece("second", second, has_hour || others);
        }
        if shape.parts > 0 {
            let all = format!("{part:03}");
            let text = all.get(..shape.parts).unwrap_or(&all);
            if !shape.second.is_empty() {
                add(
                    parts,
                    "literal",
                    if tongue.point == "," { "," } else { "." },
                );
            }
            add(parts, "fractionalSecond", text);
        }
        if has_hour && shape.minute.is_empty() && !is_half {
            add(parts, "literal", tongue.hour_word);
        }
        if has_hour && is_half && !tongue.half_first {
            add(parts, "literal", " ");
            add(parts, "dayPeriod", half);
        }
        if !shape.zone.is_empty() {
            if !parts.is_empty() {
                add(parts, "literal", " ");
            }
            add(
                parts,
                "timeZoneName",
                &zone_words(self.zone, shape.zone, minutes),
            );
        }
    }

    pub fn say(&self, time: f64, own: i32) -> Vec<Part> {
        let minutes = self.zone.minutes(time, own);
        let local = time + f64::from(minutes) * 60_000.0;
        let fields = dates::fields(local);
        let week = crate::numbers::to_usize(dates::week_day(local));
        let (mut date, mut hours) = (Vec::new(), Vec::new());
        self.date(&fields, week, &mut date);
        self.time(&fields, minutes, &mut hours);
        if date.is_empty() || hours.is_empty() {
            date.append(&mut hours);
            return date;
        }
        let is_long = matches!(self.date_style, "full" | "long");
        let join = self.tongue.joins[usize::from(is_long)];
        let (first, second) = if self.tongue.time_first {
            (hours, date)
        } else {
            (date, hours)
        };
        let mut parts = first;
        add(&mut parts, "literal", join);
        for (kind, text) in second {
            add(&mut parts, kind, &text);
        }
        parts
    }
}

fn zone_words(zone: Zone, shown: &str, minutes: i32) -> String {
    let is_universal = zone == Zone::Known(0);
    let is_long = shown.starts_with("long");
    if is_universal && !shown.ends_with("Offset") {
        return if is_long {
            "Coordinated Universal Time".into()
        } else {
            "UTC".into()
        };
    }
    if minutes == 0 {
        return "GMT".into();
    }
    if is_long {
        return format!("GMT{}", offset_text(minutes));
    }
    let sign = if minutes < 0 { '-' } else { '+' };
    let (hours, rest) = (minutes.abs() / 60, minutes.abs() % 60);
    if rest == 0 {
        format!("GMT{sign}{hours}")
    } else {
        format!("GMT{sign}{hours}:{rest:02}")
    }
}
