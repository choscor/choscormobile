use super::{class, dates, method};
use crate::heap::{ObjectRef, Value};
use crate::letters::Letters;
use crate::names;
use crate::numbers;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Known, Native};
use crate::shape::Flags;
use crate::speech::days::{Days, Shape, ZONES, Zone};
use crate::speech::figures::{Amount, Figures, Notation, Size, Style, currency_places, is_unit};
use crate::speech::tags::{Tag, is_language, is_region, is_script, is_type, is_variant};
use crate::speech::tongues::{CURRENCIES, TONGUES, Tongue, UNITS};
use crate::speech::{Order, Part, Speaker, joined};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const CYCLES: &[&str] = &["h11", "h12", "h23", "h24"];
const TEXT_STYLES: &[&str] = &["narrow", "short", "long"];
const DIGITS: &[&str] = &["2-digit", "numeric"];
const MONTHS: &[&str] = &["2-digit", "numeric", "narrow", "short", "long"];
const STYLES: &[&str] = &["full", "long", "medium", "short"];
const ROUNDINGS: &[&str] = &[
    "ceil",
    "floor",
    "expand",
    "trunc",
    "halfCeil",
    "halfFloor",
    "halfExpand",
    "halfTrunc",
    "halfEven",
];
const ZONE_NAMES: &[&str] = &[
    "short",
    "long",
    "shortOffset",
    "longOffset",
    "shortGeneric",
    "longGeneric",
];
const WEEK_DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const MATCHERS: &[&str] = &["lookup", "best fit"];
const SPANS: [&str; 8] = [
    "second", "minute", "hour", "day", "week", "month", "quarter", "year",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Day,
    Time,
    Any,
}

static FIGURES: Native = class("NumberFormat", 0, |e, c| {
    let figures = e.new_figures(c)?;
    e.speaker(c, Known::SpokenNumbers, Speaker::Figures(figures))
});

static DAYS: Native = class("DateTimeFormat", 0, |e, c| {
    let (tags, options) = (e.argument(c, 0), e.argument(c, 1));
    let days = e.days_for(tags, options, Needs::Any, Needs::Day)?;
    e.speaker(c, Known::SpokenDays, Speaker::Days(days))
});

static PLURAL: Native = class("PluralRules", 0, |e, c| {
    e.only_new(c)?;
    let (tongue, tag, options) = e.spoken(c)?;
    let kind = e.choice(options, "type", &["cardinal", "ordinal"], "cardinal")?;
    let mut figures = Figures::plain(tongue, tag);
    e.read_notation(options, &mut figures)?;
    e.read_digits(options, &mut figures, (0, 3))?;
    let shown = e.choice(options, "compactDisplay", &["short", "long"], "short")?;
    figures.is_long = shown == "long";
    let speaker = Speaker::Plural(figures, kind == "ordinal");
    e.speaker(c, Known::SpokenPlurals, speaker)
});

static ORDER: Native = class("Collator", 0, |e, c| {
    let tags = e.argument(c, 0);
    let (_, mut tag, options) = e.spoken(c)?;
    let asked = e.tags_in(tags)?;
    let asked = asked.iter().find(|tag| tag.tongue().is_some());
    let asked = asked.cloned().unwrap_or_default();
    let usage = e.choice(options, "usage", &["sort", "search"], "sort")?;
    let is_numeric = e.flag(options, "numeric")?;
    let own_numeric = asked.key("kn").map(|value| value != "false");
    let firsts = ["upper", "lower", "false"];
    let own_first = firsts
        .into_iter()
        .find(|first| asked.key("kf") == Some(first));
    let upper_first = e.choice(options, "caseFirst", &firsts, "")?;
    let mut keys = String::new();
    if let Some(first) = own_first.filter(|first| ["", first].contains(&upper_first)) {
        keys.push_str("-kf-");
        keys.push_str(first);
    }
    if own_numeric.is_some() && (is_numeric.is_none() || is_numeric == own_numeric) {
        keys.push_str(if own_numeric == Some(true) {
            "-kn"
        } else {
            "-kn-false"
        });
    }
    if !keys.is_empty() {
        tag = format!("{tag}-u{keys}");
    }
    let upper_first = if upper_first.is_empty() {
        own_first.unwrap_or("false")
    } else {
        upper_first
    };
    let is_numeric = is_numeric.or(own_numeric).unwrap_or(false);
    let all = ["base", "accent", "case", "variant"];
    let sensitivity = e.choice(options, "sensitivity", &all, "variant")?;
    let skips_marks = e.flag(options, "ignorePunctuation")?.unwrap_or(false);
    let order = Order {
        tag,
        usage,
        sensitivity,
        is_numeric,
        upper_first,
        skips_marks,
    };
    e.speaker(c, Known::SpokenOrder, Speaker::Order(order))
});

static DISTANCE: Native = class("RelativeTimeFormat", 0, |e, c| {
    e.only_new(c)?;
    let (tongue, tag, options) = e.spoken(c)?;
    let (tongue, tag) = if matches!(tongue.tag, "en" | "en-GB" | "vi") {
        (tongue, tag)
    } else {
        (&TONGUES[0], "en".into())
    };
    let style = e.choice(options, "style", &["long", "short", "narrow"], "long")?;
    let numeric = e.choice(options, "numeric", &["always", "auto"], "always")?;
    let figures = Figures::plain(tongue, tag);
    let speaker = Speaker::Distance(figures, style, numeric == "auto");
    e.speaker(c, Known::SpokenDistance, speaker)
});

static LIST: Native = class("ListFormat", 0, |e, c| {
    e.only_new(c)?;
    let options = e.strict_options(c)?;
    let (tongue, tag) = e.tongue_for(e.argument(c, 0), options)?;
    let kinds = ["conjunction", "disjunction", "unit"];
    let kind = e.choice(options, "type", &kinds, "conjunction")?;
    let style = e.choice(options, "style", &["long", "short", "narrow"], "long")?;
    let speaker = Speaker::List(tongue, tag, kind, style);
    e.speaker(c, Known::SpokenList, speaker)
});

static CUTTER: Native = class("Segmenter", 0, |e, c| {
    e.only_new(c)?;
    let options = e.strict_options(c)?;
    let (_, tag) = e.tongue_for(e.argument(c, 0), options)?;
    let kinds = ["grapheme", "word", "sentence"];
    let kind = e.choice(options, "granularity", &kinds, "grapheme")?;
    e.speaker(c, Known::SpokenCutter, Speaker::Cutter(tag, kind))
});

static NAMES: Native = class("DisplayNames", 2, |e, c| {
    e.only_new(c)?;
    if e.argument(c, 1) == Value::Undefined {
        return Err(e.wrong("DisplayNames needs options"));
    }
    let options = e.strict_options(c)?;
    let (_, tag) = e.tongue_for(e.argument(c, 0), options)?;
    let style = e.choice(options, "style", TEXT_STYLES, "long")?;
    let kinds = [
        "language",
        "region",
        "script",
        "currency",
        "calendar",
        "dateTimeField",
    ];
    let kind = e.choice(options, "type", &kinds, "")?;
    if kind.is_empty() {
        return Err(e.wrong("DisplayNames needs a type"));
    }
    let fallback = e.choice(options, "fallback", &["code", "none"], "code")?;
    let dialects = ["dialect", "standard"];
    let dialect = e.choice(options, "languageDisplay", &dialects, "dialect")?;
    let words = [style, if kind == "language" { dialect } else { "" }];
    let speaker = Speaker::Names(tag, kind, words, fallback == "code");
    e.speaker(c, Known::SpokenNames, speaker)
});

type Fits = fn(&str) -> bool;

static TAG: Native = class("Locale", 1, |e, c| {
    e.only_new(c)?;
    let given = e.argument(c, 0);
    let mut tag = match given {
        Value::Object(object) => match e.speaker_in(object) {
            Some(Speaker::Tag(tag)) => tag,
            _ => e.tag_from(given)?,
        },
        Value::Text(_) => e.tag_from(given)?,
        _ => return Err(e.wrong("A locale must be a text or an object")),
    };
    let options = match e.argument(c, 1) {
        Value::Undefined => Value::Undefined,
        options => Value::Object(e.to_object(options)?),
    };
    let parts: [(&str, Fits, usize); 3] = [
        ("language", is_language, 0),
        ("script", is_script, 1),
        ("region", is_region, 2),
    ];
    for (name, fits, part) in parts {
        let Some(text) = e.text_option(options, name)? else {
            continue;
        };
        if !fits(&text) {
            return Err(e.bad_tag());
        }
        let whole = match part {
            0 => text,
            _ => format!("und-{text}"),
        };
        let read = Tag::read(&whole).unwrap_or_default();
        match part {
            0 => tag.language = read.language,
            1 => tag.script = read.script,
            _ => tag.region = read.region,
        }
    }
    if let Some(text) = e.text_option(options, "variants")? {
        let all: Vec<String> = text.split('-').map(str::to_ascii_lowercase).collect();
        let is_double = |place: usize| all[..place].contains(&all[place]);
        if all.iter().any(|part| !is_variant(part)) || (0..all.len()).any(is_double) {
            return Err(e.bad_tag());
        }
        tag.variants = all;
        tag.variants.sort();
    }
    for (name, key) in [("calendar", "ca"), ("collation", "co")] {
        e.key_option(options, &mut tag, name, key)?;
    }
    if let Some(text) = e.text_option(options, "firstDayOfWeek")? {
        let place = text.parse::<usize>().ok().filter(|place| *place < 8);
        let day = place.map_or(&*text, |place| WEEK_DAYS[place % 7]);
        if !is_type(day) {
            return Err(e.bad_tag());
        }
        tag.set_key("fw", day);
    }
    let cycle = e.choice(options, "hourCycle", CYCLES, "")?;
    let first = e.choice(options, "caseFirst", &["upper", "lower", "false"], "")?;
    for (key, value) in [("hc", cycle), ("kf", first)] {
        if !value.is_empty() {
            tag.set_key(key, value);
        }
    }
    if let Some(is_numeric) = e.flag(options, "numeric")? {
        tag.set_key("kn", if is_numeric { "true" } else { "false" });
    }
    e.key_option(options, &mut tag, "numberingSystem", "nu")?;
    e.speaker(c, Known::SpokenTag, Speaker::Tag(tag))
});

static SUPPORTED: &[Native] = &[method("supportedLocalesOf", 1, |e, c| {
    let tags = e.argument(c, 0);
    let tags = e.tags_in(tags)?;
    let options = match e.argument(c, 1) {
        Value::Undefined => Value::Undefined,
        options => Value::Object(e.to_object(options)?),
    };
    e.choice(options, "localeMatcher", MATCHERS, "best fit")?;
    let known = tags.iter().filter(|tag| tag.tongue().is_some());
    let known: Vec<String> = known.map(Tag::text).collect();
    Ok(e.texts(&known))
})];

static SAY_NUMBER: Native = method("", 1, |e, c| {
    let (own, value) = (e.data(c, 0), e.argument(c, 0));
    let Speaker::Figures(figures) = e.this_speaker(own, Known::SpokenNumbers)? else {
        return Ok(Value::Undefined);
    };
    let amount = e.amount(value)?;
    Ok(e.heap.str(&joined(&figures.say(&amount))))
});

static SAY_DAY: Native = method("", 1, |e, c| {
    let (own, value) = (e.data(c, 0), e.argument(c, 0));
    let parts = e.day_parts(own, value)?;
    Ok(e.heap.str(&joined(&parts)))
});

static COMPARE: Native = method("", 2, |e, c| {
    let own = e.data(c, 0);
    let (one, two) = (e.argument(c, 0), e.argument(c, 1));
    let Speaker::Order(order) = e.this_speaker(own, Known::SpokenOrder)? else {
        return Ok(Value::Undefined);
    };
    e.compare_by(one, two, &order)
});

static FIGURES_METHODS: &[Native] = &[
    method("get format", 0, |e, c| {
        e.bound(c.this, Known::SpokenNumbers, &SAY_NUMBER)
    }),
    method("formatToParts", 1, |e, c| {
        let (figures, amount) = e.figures_and_amount(c, 0)?;
        let parts = figures.say(&amount);
        e.parts(&parts)
    }),
    method("formatRange", 2, |e, c| {
        let parts = e.figures_range(c)?;
        let text: String = parts.iter().map(|(part, _)| part.1.as_str()).collect();
        Ok(e.heap.str(&text))
    }),
    method("formatRangeToParts", 2, |e, c| {
        let parts = e.figures_range(c)?;
        e.sourced(&parts)
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::Figures(figures) = e.this_speaker(c.this, Known::SpokenNumbers)? else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        let style = match figures.style {
            Style::Decimal => "decimal",
            Style::Percent => "percent",
            Style::Currency => "currency",
            Style::Unit => "unit",
        };
        let words = [
            ("locale", figures.tag.as_str()),
            ("numberingSystem", "latn"),
            ("style", style),
        ];
        e.put_texts(out, &words)?;
        if figures.style == Style::Currency {
            let sign = if figures.is_accounting {
                "accounting"
            } else {
                "standard"
            };
            let words = [
                ("currency", figures.currency.as_str()),
                ("currencyDisplay", figures.currency_shown),
                ("currencySign", sign),
            ];
            e.put_texts(out, &words)?;
        }
        if figures.style == Style::Unit {
            let words = [
                ("unit", figures.unit.as_str()),
                ("unitDisplay", figures.unit_shown),
            ];
            e.put_texts(out, &words)?;
        }
        e.put_digits(out, &figures)?;
        let groups = match figures.grouping {
            "false" => Value::Bool(false),
            words => e.heap.str(words),
        };
        e.put(out, "useGrouping", groups)?;
        e.put_notation(out, &figures)?;
        e.put_texts(out, &[("signDisplay", figures.signs)])?;
        e.put_rounding(out, &figures)?;
        Ok(Value::Object(out))
    }),
];

static DAYS_METHODS: &[Native] = &[
    method("get format", 0, |e, c| {
        e.bound(c.this, Known::SpokenDays, &SAY_DAY)
    }),
    method("formatToParts", 1, |e, c| {
        let value = e.argument(c, 0);
        let parts = e.day_parts(c.this, value)?;
        e.parts(&parts)
    }),
    method("formatRange", 2, |e, c| {
        let parts = e.days_range(c)?;
        let text: String = parts.iter().map(|(part, _)| part.1.as_str()).collect();
        Ok(e.heap.str(&text))
    }),
    method("formatRangeToParts", 2, |e, c| {
        let parts = e.days_range(c)?;
        e.sourced(&parts)
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::Days(days) = e.this_speaker(c.this, Known::SpokenDays)? else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        let zone = days.zone.name(e.own_minutes());
        let words = [
            ("locale", days.tag.as_str()),
            ("calendar", "gregory"),
            ("numberingSystem", "latn"),
            ("timeZone", &zone),
        ];
        e.put_texts(out, &words)?;
        let shape = &days.shape;
        if !shape.hour.is_empty() {
            e.put_texts(out, &[("hourCycle", days.cycle)])?;
            let is_half = matches!(days.cycle, "h11" | "h12");
            e.put(out, "hour12", Value::Bool(is_half))?;
        }
        if days.date_style.is_empty() && days.time_style.is_empty() {
            let words = [
                ("weekday", shape.weekday),
                ("era", shape.era),
                ("year", shape.year),
                ("month", shape.month),
                ("day", shape.day),
                ("dayPeriod", shape.period),
                ("hour", shape.hour),
                ("minute", shape.minute),
                ("second", shape.second),
            ];
            e.put_texts(out, &words)?;
            if shape.parts > 0 {
                let count = Value::Number(numbers::from_usize(shape.parts));
                e.put(out, "fractionalSecondDigits", count)?;
            }
            e.put_texts(out, &[("timeZoneName", shape.zone)])?;
        }
        let words = [
            ("dateStyle", days.date_style),
            ("timeStyle", days.time_style),
        ];
        e.put_texts(out, &words)?;
        Ok(Value::Object(out))
    }),
];

static PLURAL_METHODS: &[Native] = &[
    method("select", 1, |e, c| {
        let (word, _) = e.plural(c, 0)?;
        Ok(e.heap.str(word))
    }),
    method("selectRange", 2, |e, c| {
        for place in 0..2 {
            e.this_speaker(c.this, Known::SpokenPlurals)?;
            if e.argument(c, place) == Value::Undefined {
                return Err(e.wrong("This needs two numbers"));
            }
            let value = e.argument(c, place);
            if e.to_number(value)?.is_nan() {
                return Err(e.out_of_range("The number is not valid"));
            }
        }
        let (word, _) = e.plural(c, 1)?;
        Ok(e.heap.str(word))
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::Plural(figures, is_order) = e.this_speaker(c.this, Known::SpokenPlurals)?
        else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        let kind = if is_order { "ordinal" } else { "cardinal" };
        e.put_texts(out, &[("locale", figures.tag.as_str()), ("type", kind)])?;
        e.put_notation(out, &figures)?;
        e.put_digits(out, &figures)?;
        let mut all = Vec::new();
        for known in ["few", "many", "one", "two", "zero", "other"] {
            let finds = |number: u32| {
                let digits = format!("{number}").into_bytes();
                let point = i32::try_from(digits.len()).unwrap_or(0);
                figures.plural(&Amount::of(false, digits, point), is_order) == known
            };
            if known == "other" || (0..30).any(finds) {
                all.push(String::from(known));
            }
        }
        let all = e.texts(&all);
        e.put(out, "pluralCategories", all)?;
        e.put_rounding(out, &figures)?;
        Ok(Value::Object(out))
    }),
];

static ORDER_METHODS: &[Native] = &[
    method("get compare", 0, |e, c| {
        e.bound(c.this, Known::SpokenOrder, &COMPARE)
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::Order(order) = e.this_speaker(c.this, Known::SpokenOrder)? else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        let words = [
            ("locale", order.tag.as_str()),
            ("usage", order.usage),
            ("sensitivity", order.sensitivity),
        ];
        e.put_texts(out, &words)?;
        e.put(out, "ignorePunctuation", Value::Bool(order.skips_marks))?;
        e.put_texts(out, &[("collation", "default")])?;
        e.put(out, "numeric", Value::Bool(order.is_numeric))?;
        e.put_texts(out, &[("caseFirst", order.upper_first)])?;
        Ok(Value::Object(out))
    }),
];

static DISTANCE_METHODS: &[Native] = &[
    method("format", 2, |e, c| {
        let parts = e.distance(c)?;
        let text: String = parts.iter().map(|(part, _)| part.1.as_str()).collect();
        Ok(e.heap.str(&text))
    }),
    method("formatToParts", 2, |e, c| {
        let parts = e.distance(c)?;
        let mut all = Vec::new();
        for ((kind, text), unit) in parts {
            let value = e.part(kind, &text)?;
            if !unit.is_empty() {
                e.put_texts(value, &[("unit", unit)])?;
            }
            all.push(Value::Object(value));
        }
        Ok(e.array(all))
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::Distance(figures, style, is_auto) =
            e.this_speaker(c.this, Known::SpokenDistance)?
        else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        let words = [
            ("locale", figures.tag.as_str()),
            ("style", style),
            ("numeric", if is_auto { "auto" } else { "always" }),
            ("numberingSystem", "latn"),
        ];
        e.put_texts(out, &words)?;
        Ok(Value::Object(out))
    }),
];

static LIST_METHODS: &[Native] = &[
    method("format", 1, |e, c| {
        let parts = e.joined_list(c)?;
        Ok(e.heap.str(&joined(&parts)))
    }),
    method("formatToParts", 1, |e, c| {
        let parts = e.joined_list(c)?;
        e.parts(&parts)
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::List(_, tag, kind, style) = e.this_speaker(c.this, Known::SpokenList)? else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        e.put_texts(out, &[("locale", &tag), ("type", kind), ("style", style)])?;
        Ok(Value::Object(out))
    }),
];

static CUTTER_METHODS: &[Native] = &[
    method("segment", 1, |e, c| {
        let Speaker::Cutter(_, kind) = e.this_speaker(c.this, Known::SpokenCutter)? else {
            return Ok(Value::Undefined);
        };
        let given = e.argument(c, 0);
        let given = Value::Text(e.to_text(given)?);
        e.segments(given, kind)
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::Cutter(tag, kind) = e.this_speaker(c.this, Known::SpokenCutter)? else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        e.put_texts(out, &[("locale", &tag), ("granularity", kind)])?;
        Ok(Value::Object(out))
    }),
];

static CONTAINING: &[Native] = &[method("containing", 1, |e, c| {
    let own = e.object_argument(c.this)?;
    let wanted = e.argument(c, 0);
    let wanted = e.to_whole(wanted)?;
    let all = e.heap.object(own).elements.clone();
    let mut found = Value::Undefined;
    for value in all {
        let name = e.heap.atoms.intern("index");
        let start = e.get(value, name)?;
        if e.to_number(start)? > wanted {
            return Ok(found);
        }
        found = value;
    }
    let Value::Object(last) = found else {
        return Ok(Value::Undefined);
    };
    let input = e.heap.atoms.intern("input");
    let input = e.get(Value::Object(last), input)?;
    let size = e.letters(input)?.len();
    let fits = wanted >= 0.0 && wanted < numbers::from_usize(size);
    Ok(if fits { found } else { Value::Undefined })
})];

static NAMES_METHODS: &[Native] = &[
    method("of", 1, |e, c| {
        let Speaker::Names(_, kind, _, gives_code) = e.this_speaker(c.this, Known::SpokenNames)?
        else {
            return Ok(Value::Undefined);
        };
        let code = e.argument(c, 0);
        let code = e.letters(code)?.text();
        let found = match kind {
            "language" => Tag::read(&code)
                .filter(|tag| tag.keys.is_empty() && tag.others.is_empty())
                .map(|tag| tag.base()),
            "region" => is_region(&code).then(|| code.to_ascii_uppercase()),
            "script" => is_script(&code)
                .then(|| Tag::read(&format!("und-{code}")).unwrap_or_default().script),
            "currency" => is_currency(&code).then(|| code.to_ascii_uppercase()),
            "calendar" => is_type(&code).then(|| code.to_ascii_lowercase()),
            _ => {
                let fields = [
                    "era",
                    "year",
                    "quarter",
                    "month",
                    "weekOfYear",
                    "weekday",
                    "day",
                    "dayPeriod",
                    "hour",
                    "minute",
                    "second",
                    "timeZoneName",
                ];
                fields.contains(&&*code).then_some(code)
            }
        };
        let Some(found) = found else {
            return Err(e.out_of_range("The code is not valid"));
        };
        Ok(if gives_code {
            e.heap.str(&found)
        } else {
            Value::Undefined
        })
    }),
    method("resolvedOptions", 0, |e, c| {
        let Speaker::Names(tag, kind, words, gives_code) =
            e.this_speaker(c.this, Known::SpokenNames)?
        else {
            return Ok(Value::Undefined);
        };
        let out = e.new_object();
        let words = [
            ("locale", tag.as_str()),
            ("style", words[0]),
            ("type", kind),
            ("fallback", if gives_code { "code" } else { "none" }),
            ("languageDisplay", words[1]),
        ];
        e.put_texts(out, &words)?;
        Ok(Value::Object(out))
    }),
];

macro_rules! tagged {
    ($($name:literal $read:expr;)*) => {
        &[$(method($name, 0, |e, c| {
            let tag = e.this_tag(c)?;
            let read: fn(&Tag) -> Option<String> = $read;
            Ok(match read(&tag) {
                Some(text) => e.heap.str(&text),
                None => Value::Undefined,
            })
        }),)*]
    };
}

fn filled(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.into())
}

static TAG_TEXTS: &[Native] = tagged! {
    "toString" |tag| Some(tag.text());
    "get baseName" |tag| Some(tag.base());
    "get language" |tag| Some(tag.language.clone());
    "get script" |tag| filled(&tag.script);
    "get region" |tag| filled(&tag.region);
    "get variants" |tag| filled(&tag.variants.join("-"));
    "get calendar" |tag| tag.key("ca").map(String::from);
    "get collation" |tag| tag.key("co").map(String::from);
    "get firstDayOfWeek" |tag| tag.key("fw").map(String::from);
    "get hourCycle" |tag| tag.key("hc").map(String::from);
    "get caseFirst" |tag| tag.key("kf").map(String::from);
    "get numberingSystem" |tag| tag.key("nu").map(String::from);
};

static TAG_METHODS: &[Native] = &[
    method("get numeric", 0, |e, c| {
        let tag = e.this_tag(c)?;
        Ok(Value::Bool(tag.key("kn") == Some("")))
    }),
    method("maximize", 0, |e, c| {
        let tag = e.this_tag(c)?.fuller();
        Ok(e.new_speaker(Known::SpokenTag, Speaker::Tag(tag)))
    }),
    method("minimize", 0, |e, c| {
        let tag = e.this_tag(c)?.shorter();
        Ok(e.new_speaker(Known::SpokenTag, Speaker::Tag(tag)))
    }),
    method("getTextInfo", 0, |e, c| {
        let tag = e.this_tag(c)?;
        let out = e.new_object();
        let way = if tag.is_backward() { "rtl" } else { "ltr" };
        e.put_texts(out, &[("direction", way)])?;
        Ok(Value::Object(out))
    }),
    method("getWeekInfo", 0, |e, c| {
        let tag = e.this_tag(c)?.fuller();
        let out = e.new_object();
        let starts_sunday = ["US", "JP", "KR", "BR", "CA", "ID", "TH", "IN", "TW", "HK"];
        let first = if starts_sunday.contains(&&*tag.region) {
            7.0
        } else {
            1.0
        };
        let named = WEEK_DAYS.iter().position(|day| tag.key("fw") == Some(day));
        let first = named.map_or(first, |day| {
            if day == 0 {
                7.0
            } else {
                numbers::from_usize(day)
            }
        });
        e.put(out, "firstDay", Value::Number(first))?;
        let weekend = e.array(Vec::from([6.0, 7.0].map(Value::Number)));
        e.put(out, "weekend", weekend)?;
        Ok(Value::Object(out))
    }),
    method("getHourCycles", 0, |e, c| {
        let tag = e.this_tag(c)?;
        let is_half = tag.tongue().is_some_and(|tongue| tongue.is_half);
        let own = if is_half { "h12" } else { "h23" };
        Ok(e.texts(&[tag.key("hc").unwrap_or(own).into()]))
    }),
    method("getCalendars", 0, |e, c| {
        let tag = e.this_tag(c)?;
        Ok(e.texts(&[tag.key("ca").unwrap_or("gregory").into()]))
    }),
    method("getCollations", 0, |e, c| {
        let tag = e.this_tag(c)?;
        Ok(e.texts(&[tag.key("co").unwrap_or("emoji").into()]))
    }),
    method("getNumberingSystems", 0, |e, c| {
        let tag = e.this_tag(c)?;
        Ok(e.texts(&[tag.key("nu").unwrap_or("latn").into()]))
    }),
];

static INTL_METHODS: &[Native] = &[
    method("getCanonicalLocales", 1, |e, c| {
        let tags = e.argument(c, 0);
        let tags = e.tags_in(tags)?;
        let tags: Vec<String> = tags.iter().map(Tag::text).collect();
        Ok(e.texts(&tags))
    }),
    method("supportedValuesOf", 1, |e, c| {
        let key = e.argument(c, 0);
        let key = e.letters(key)?.text();
        let mut all: Vec<String> = match &*key {
            "calendar" => Vec::from(["gregory".into()]),
            "collation" => Vec::from(["emoji".into()]),
            "numberingSystem" => Vec::from(["latn".into()]),
            "currency" => {
                let codes = CURRENCIES.iter().map(|(code, ..)| *code);
                codes.chain(["USD"]).map(String::from).collect()
            }
            "timeZone" => ZONES.iter().map(|(name, ..)| (*name).into()).collect(),
            "unit" => UNITS.iter().map(|(name, _)| (*name).into()).collect(),
            _ => return Err(e.out_of_range("This is not a known key")),
        };
        all.sort();
        Ok(e.texts(&all))
    }),
];

pub fn prepare(engine: &mut Engine) {
    engine.bound = engine.heap.atoms.symbol(Letters::of(""), true);
    let intl = engine.new_object();
    engine.add_methods(intl, INTL_METHODS);
    engine.add_tag(intl, "Intl");
    let none: &'static [Native] = &[];
    let classes: [(&'static Native, Known, &'static [Native], &'static [Native]); 9] = [
        (&FIGURES, Known::SpokenNumbers, SUPPORTED, FIGURES_METHODS),
        (&DAYS, Known::SpokenDays, SUPPORTED, DAYS_METHODS),
        (&PLURAL, Known::SpokenPlurals, SUPPORTED, PLURAL_METHODS),
        (&ORDER, Known::SpokenOrder, SUPPORTED, ORDER_METHODS),
        (
            &DISTANCE,
            Known::SpokenDistance,
            SUPPORTED,
            DISTANCE_METHODS,
        ),
        (&LIST, Known::SpokenList, SUPPORTED, LIST_METHODS),
        (&CUTTER, Known::SpokenCutter, SUPPORTED, CUTTER_METHODS),
        (&NAMES, Known::SpokenNames, SUPPORTED, NAMES_METHODS),
        (&TAG, Known::SpokenTag, none, TAG_METHODS),
    ];
    for (native, known, statics, methods) in classes {
        let prototype = engine.fresh_prototype(known, Known::Object);
        let class = engine.add_class(native, prototype, statics, methods);
        if known == Known::SpokenTag {
            engine.add_methods(prototype, TAG_TEXTS);
        }
        engine.add_tag(prototype, &format!("Intl.{}", native.name));
        engine.add_value(intl, native.name, Value::Object(class), Flags::HIDDEN);
    }
    engine.add_global("Intl", Value::Object(intl));
}

fn is_currency(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_alphabetic())
}

type Sourced = Vec<(Part, &'static str)>;

fn ranged(start: &[Part], end: &[Part]) -> Sourced {
    let of = |parts: &[Part], source: &'static str| -> Sourced {
        parts.iter().map(|part| (part.clone(), source)).collect()
    };
    if start == end {
        return of(start, "shared");
    }
    let mut all = of(start, "startRange");
    all.push((("literal", " – ".into()), "shared"));
    all.extend(of(end, "endRange"));
    all
}

fn span_words(is_ours: bool, style: &str, unit: usize, is_one: bool) -> String {
    let name = SPANS[unit];
    if is_ours {
        let words = ["giây", "phút", "giờ", "ngày", "tuần", "tháng", "quý", "năm"];
        return words[unit].into();
    }
    if style == "long" {
        return if is_one {
            name.into()
        } else {
            format!("{name}s")
        };
    }
    let short = ["sec.", "min.", "hr.", "day", "wk.", "mo.", "qtr.", "yr."];
    match name {
        "day" if !is_one => "days".into(),
        "quarter" if !is_one => "qtrs.".into(),
        _ => short[unit].into(),
    }
}

fn near_words(is_ours: bool, unit: usize, away: f64, is_back: bool) -> Option<String> {
    let place = match away {
        -1.0 => 0,
        0.0 if is_back || away == 0.0 => 1,
        1.0 => 2,
        _ => return None,
    };
    if is_ours {
        let words: [[&str; 3]; 8] = [
            ["", "bây giờ", ""],
            ["", "phút này", ""],
            ["", "giờ này", ""],
            ["hôm qua", "hôm nay", "ngày mai"],
            ["tuần trước", "tuần này", "tuần sau"],
            ["tháng trước", "tháng này", "tháng sau"],
            ["quý trước", "quý này", "quý sau"],
            ["năm ngoái", "năm nay", "năm sau"],
        ];
        return filled(words[unit][place]);
    }
    match SPANS[unit] {
        "second" => (place == 1).then(|| "now".into()),
        "day" => Some(["yesterday", "today", "tomorrow"][place].into()),
        name if matches!(name, "minute" | "hour") => (place == 1).then(|| format!("this {name}")),
        name => Some(format!("{} {name}", ["last", "this", "next"][place])),
    }
}

impl Engine {
    fn bad_tag(&mut self) -> crate::run::Thrown {
        self.out_of_range("Incorrect locale information provided")
    }

    fn tag_from(&mut self, value: Value) -> Done<Tag> {
        let text = self.letters(value)?.text();
        Tag::read(&text).ok_or_else(|| self.bad_tag())
    }

    fn speaker_in(&self, object: ObjectRef) -> Option<Speaker> {
        match &self.heap.object(object).kind {
            Kind::Speaker(speaker) => Some((**speaker).clone()),
            _ => None,
        }
    }

    fn this_speaker(&mut self, value: Value, known: Known) -> Done<Speaker> {
        let found = value.object().and_then(|object| self.speaker_in(object));
        let fits = found.as_ref().is_some_and(|speaker| {
            let own = match speaker {
                Speaker::Figures(_) => Known::SpokenNumbers,
                Speaker::Days(_) => Known::SpokenDays,
                Speaker::Plural(..) => Known::SpokenPlurals,
                Speaker::Order(_) => Known::SpokenOrder,
                Speaker::Distance(..) => Known::SpokenDistance,
                Speaker::List(..) => Known::SpokenList,
                Speaker::Cutter(..) => Known::SpokenCutter,
                Speaker::Names(..) => Known::SpokenNames,
                Speaker::Tag(_) => Known::SpokenTag,
            };
            own == known
        });
        match found {
            Some(speaker) if fits => Ok(speaker),
            _ => Err(self.wrong("This method was called on the wrong object")),
        }
    }

    fn this_tag(&mut self, call: &Call) -> Done<Tag> {
        match self.this_speaker(call.this, Known::SpokenTag)? {
            Speaker::Tag(tag) => Ok(tag),
            _ => Err(self.bad_tag()),
        }
    }

    fn new_speaker(&mut self, known: Known, speaker: Speaker) -> Value {
        let prototype = self.known(known);
        let kind = Kind::Speaker(Box::new(speaker));
        Value::Object(self.heap.plain(Some(prototype), kind))
    }

    fn speaker(&mut self, call: &Call, known: Known, speaker: Speaker) -> Done<Value> {
        let prototype = match call.new_target {
            Some(new_target) => self.prototype_of(new_target, known)?,
            None => self.known(known),
        };
        let kind = Kind::Speaker(Box::new(speaker));
        Ok(Value::Object(self.heap.plain(Some(prototype), kind)))
    }

    fn bound(&mut self, own: Value, known: Known, native: &'static Native) -> Done<Value> {
        self.this_speaker(own, known)?;
        let Value::Object(object) = own else {
            return Ok(Value::Undefined);
        };
        if let Some(found) = self.slot_value(object, self.bound) {
            return Ok(found);
        }
        let function = Value::Object(self.native(native, &[own]));
        self.heap
            .add_slot(object, self.bound, function, Flags::HIDDEN);
        Ok(function)
    }

    fn texts(&mut self, all: &[String]) -> Value {
        let all: Vec<Value> = all.iter().map(|text| self.heap.str(text)).collect();
        self.array(all)
    }

    fn put_texts(&mut self, object: ObjectRef, all: &[(&str, &str)]) -> Done<()> {
        for (name, text) in all.iter().filter(|(_, text)| !text.is_empty()) {
            let text = self.heap.str(text);
            self.put(object, name, text)?;
        }
        Ok(())
    }

    fn part(&mut self, kind: &str, text: &str) -> Done<ObjectRef> {
        let object = self.new_object();
        let (kind, text) = (self.heap.str(kind), self.heap.str(text));
        self.put(object, "type", kind)?;
        self.put(object, "value", text)?;
        Ok(object)
    }

    fn parts(&mut self, parts: &[Part]) -> Done<Value> {
        let list = self.array(Vec::new());
        for (kind, text) in parts {
            let part = self.part(kind, text)?;
            if let Value::Object(list) = list {
                self.append(list, Value::Object(part));
            }
        }
        Ok(list)
    }

    fn sourced(&mut self, parts: &Sourced) -> Done<Value> {
        let list = self.array(Vec::new());
        for ((kind, text), source) in parts {
            let part = self.part(kind, text)?;
            self.put_texts(part, &[("source", source)])?;
            if let Value::Object(list) = list {
                self.append(list, Value::Object(part));
            }
        }
        Ok(list)
    }

    fn tags_in(&mut self, value: Value) -> Done<Vec<Tag>> {
        if value == Value::Undefined {
            return Ok(Vec::new());
        }
        if matches!(value, Value::Text(_)) {
            return Ok(Vec::from([self.tag_from(value)?]));
        }
        let object = self.to_object(value)?;
        if let Some(Speaker::Tag(tag)) = self.speaker_in(object) {
            return Ok(Vec::from([tag]));
        }
        let length = self.length_of(object)?;
        let mut tags: Vec<Tag> = Vec::new();
        for place in 0..numbers::to_usize(length) {
            self.count_step()?;
            let key = self.to_key(Value::Number(numbers::from_usize(place)))?;
            if !self.has(object, key)? {
                continue;
            }
            let value = self.get(Value::Object(object), key)?;
            let tag = match value {
                Value::Object(own) => match self.speaker_in(own) {
                    Some(Speaker::Tag(tag)) => tag,
                    _ => self.tag_from(value)?,
                },
                Value::Text(_) => self.tag_from(value)?,
                _ => return Err(self.wrong("A locale must be a text or an object")),
            };
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        Ok(tags)
    }

    fn tongue_for(&mut self, tags: Value, options: Value) -> Done<(&'static Tongue, String)> {
        let tags = self.tags_in(tags)?;
        self.choice(options, "localeMatcher", MATCHERS, "best fit")?;
        Ok(self.chosen(&tags))
    }

    fn chosen(&self, tags: &[Tag]) -> (&'static Tongue, String) {
        let own = Tag::read(&self.language);
        for tag in tags.iter().chain(&own) {
            if let Some(tongue) = tag.tongue() {
                let plain = Tag {
                    variants: Vec::new(),
                    ..tag.clone()
                };
                return (tongue, plain.base());
            }
        }
        (&TONGUES[0], "en".into())
    }

    fn strict_options(&mut self, call: &Call) -> Done<Value> {
        match self.argument(call, 1) {
            options @ (Value::Undefined | Value::Object(_)) => Ok(options),
            _ => Err(self.wrong("The options are not an object")),
        }
    }

    fn spoken(&mut self, call: &Call) -> Done<(&'static Tongue, String, Value)> {
        let options = match self.argument(call, 1) {
            Value::Undefined => Value::Undefined,
            options => Value::Object(self.to_object(options)?),
        };
        let (tongue, tag) = self.tongue_for(self.argument(call, 0), options)?;
        Ok((tongue, tag, options))
    }

    fn choice(
        &mut self,
        options: Value,
        name: &str,
        all: &[&'static str],
        other: &'static str,
    ) -> Done<&'static str> {
        let Some(text) = self.text_option(options, name)? else {
            return Ok(other);
        };
        if let Some(found) = all.iter().find(|known| **known == text) {
            return Ok(found);
        }
        let text = format!("Value {text} out of range for Intl options property {name}");
        Err(self.out_of_range(&text))
    }

    fn flag(&mut self, options: Value, name: &str) -> Done<Option<bool>> {
        if options == Value::Undefined {
            return Ok(None);
        }
        let name = self.heap.atoms.intern(name);
        let value = self.get(options, name)?;
        Ok((value != Value::Undefined).then(|| self.is_true(value)))
    }

    fn count(
        &mut self,
        options: Value,
        name: &str,
        (least, most): (usize, usize),
    ) -> Done<Option<usize>> {
        if options == Value::Undefined {
            return Ok(None);
        }
        let atom = self.heap.atoms.intern(name);
        let value = self.get(options, atom)?;
        if value == Value::Undefined {
            return Ok(None);
        }
        let number = self.to_number(value)?;
        if !(numbers::from_usize(least)..=numbers::from_usize(most)).contains(&number) {
            return Err(self.out_of_range(&format!("{name} value is out of range")));
        }
        Ok(Some(numbers::to_usize(number)))
    }

    fn key_option(&mut self, options: Value, tag: &mut Tag, name: &str, key: &str) -> Done<()> {
        if let Some(text) = self.text_option(options, name)? {
            if !is_type(&text) {
                return Err(self.bad_tag());
            }
            tag.set_key(key, &text);
        }
        Ok(())
    }

    fn new_figures(&mut self, call: &Call) -> Done<Figures> {
        let (tags, options) = (self.argument(call, 0), self.argument(call, 1));
        self.figures_for(tags, options)
    }

    fn figures_for(&mut self, tags: Value, options: Value) -> Done<Figures> {
        let options = match options {
            Value::Undefined => Value::Undefined,
            options => Value::Object(self.to_object(options)?),
        };
        let (tongue, tag) = self.tongue_for(tags, options)?;
        let mut figures = Figures::plain(tongue, tag);
        if options == Value::Undefined {
            return Ok(figures);
        }
        self.numbering(options)?;
        let styles = ["decimal", "percent", "currency", "unit"];
        figures.style = match self.choice(options, "style", &styles, "decimal")? {
            "percent" => Style::Percent,
            "currency" => Style::Currency,
            "unit" => Style::Unit,
            _ => Style::Decimal,
        };
        let code = self.text_option(options, "currency")?;
        if code.as_ref().is_some_and(|code| !is_currency(code)) {
            return Err(self.out_of_range("Invalid currency code"));
        }
        let shown = ["code", "symbol", "narrowSymbol", "name"];
        figures.currency_shown = self.choice(options, "currencyDisplay", &shown, "symbol")?;
        let signs = ["standard", "accounting"];
        let sign = self.choice(options, "currencySign", &signs, "standard")?;
        figures.is_accounting = sign == "accounting";
        let unit = self.text_option(options, "unit")?;
        if unit.as_ref().is_some_and(|unit| !is_unit(unit)) {
            return Err(self.out_of_range("Invalid unit"));
        }
        figures.unit_shown = self.choice(options, "unitDisplay", TEXT_STYLES, "short")?;
        match figures.style {
            Style::Currency => {
                let Some(code) = code else {
                    return Err(self.wrong("Currency code is required with currency style"));
                };
                figures.currency = code.to_ascii_uppercase();
            }
            Style::Unit => {
                let Some(unit) = unit else {
                    return Err(self.wrong("Unit is required with unit style"));
                };
                figures.unit = unit;
            }
            _ => {}
        }
        self.read_notation(options, &mut figures)?;
        let places = match figures.style {
            Style::Currency if figures.notation == Notation::Standard => {
                let places = currency_places(&figures.currency);
                (places, places)
            }
            Style::Percent => (0, 0),
            _ => (0, 3),
        };
        self.read_digits(options, &mut figures, places)?;
        let shown = self.choice(options, "compactDisplay", &["short", "long"], "short")?;
        figures.is_long = shown == "long";
        figures.grouping = self.grouping(options, figures.notation)?;
        let signs = ["auto", "never", "always", "exceptZero", "negative"];
        figures.signs = self.choice(options, "signDisplay", &signs, "auto")?;
        Ok(figures)
    }

    fn numbering(&mut self, options: Value) -> Done<()> {
        match self.text_option(options, "numberingSystem")? {
            Some(text) if !is_type(&text) => Err(self.out_of_range("Invalid numbering system")),
            _ => Ok(()),
        }
    }

    fn read_notation(&mut self, options: Value, figures: &mut Figures) -> Done<()> {
        let all = ["standard", "scientific", "engineering", "compact"];
        figures.notation = match self.choice(options, "notation", &all, "standard")? {
            "scientific" => Notation::Scientific,
            "engineering" => Notation::Engineering,
            "compact" => Notation::Compact,
            _ => Notation::Standard,
        };
        Ok(())
    }

    fn grouping(&mut self, options: Value, notation: Notation) -> Done<&'static str> {
        let name = self.heap.atoms.intern("useGrouping");
        let value = self.get(options, name)?;
        let other = if notation == Notation::Compact {
            "min2"
        } else {
            "auto"
        };
        Ok(match value {
            Value::Undefined => other,
            Value::Bool(true) => "always",
            value if !self.is_true(value) => "false",
            _ => {
                let all = ["min2", "auto", "always", "true", "false"];
                match self.choice(options, "useGrouping", &all, other)? {
                    "true" | "false" => other,
                    found => found,
                }
            }
        })
    }

    fn read_digits(
        &mut self,
        options: Value,
        figures: &mut Figures,
        places: (usize, usize),
    ) -> Done<()> {
        let whole = self.count(options, "minimumIntegerDigits", (1, 21))?;
        figures.least_whole = whole.unwrap_or(1);
        let least = self.count(options, "minimumFractionDigits", (0, 100))?;
        let most = self.count(options, "maximumFractionDigits", (0, 100))?;
        let few = self.count(options, "minimumSignificantDigits", (1, 21))?;
        let many = self.count(options, "maximumSignificantDigits", (few.unwrap_or(1), 21))?;
        let step = self
            .count(options, "roundingIncrement", (1, 5000))?
            .unwrap_or(1);
        let steps = [
            1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000, 2000, 2500, 5000,
        ];
        if !steps.contains(&step) {
            return Err(self.out_of_range("roundingIncrement value is out of range"));
        }
        figures.step = u32::try_from(step).unwrap_or(1);
        let places = if step == 1 {
            places
        } else {
            (places.0, places.0)
        };
        figures.rounding = self.choice(options, "roundingMode", ROUNDINGS, "halfExpand")?;
        let all = ["auto", "morePrecision", "lessPrecision"];
        figures.priority = self.choice(options, "roundingPriority", &all, "auto")?;
        let all = ["auto", "stripIfInteger"];
        let zeros = self.choice(options, "trailingZeroDisplay", &all, "auto")?;
        figures.drops_zeros = zeros == "stripIfInteger";
        let has_digits = few.is_some() || many.is_some();
        let has_places = least.is_some() || most.is_some();
        let is_auto = figures.priority == "auto";
        if least.zip(most).is_some_and(|(least, most)| least > most) {
            return Err(self.out_of_range("maximumFractionDigits value is out of range"));
        }
        if step != 1 && (has_digits || !is_auto) {
            return Err(self.wrong("roundingIncrement needs fraction digits"));
        }
        let lowest = least.unwrap_or_else(|| most.map_or(places.0, |most| most.min(places.0)));
        let highest = most.unwrap_or_else(|| places.1.max(lowest));
        if step != 1 && lowest != highest {
            return Err(self.out_of_range("roundingIncrement needs equal fraction digits"));
        }
        if is_auto && !has_digits && !has_places && figures.notation == Notation::Compact {
            figures.fraction = Some((0, 0));
            figures.digits = Some((1, 2));
            figures.priority = "morePrecision";
            return Ok(());
        }
        figures.digits = (has_digits || !is_auto).then(|| (few.unwrap_or(1), many.unwrap_or(21)));
        figures.fraction = (!has_digits || !is_auto).then_some((lowest, highest));
        Ok(())
    }

    fn put_digits(&mut self, out: ObjectRef, figures: &Figures) -> Done<()> {
        let mut all = Vec::from([("minimumIntegerDigits", figures.least_whole)]);
        if let Some((least, most)) = figures.fraction {
            all.extend([
                ("minimumFractionDigits", least),
                ("maximumFractionDigits", most),
            ]);
        }
        if let Some((least, most)) = figures.digits {
            all.extend([
                ("minimumSignificantDigits", least),
                ("maximumSignificantDigits", most),
            ]);
        }
        for (name, count) in all {
            self.put(out, name, Value::Number(numbers::from_usize(count)))?;
        }
        Ok(())
    }

    fn put_notation(&mut self, out: ObjectRef, figures: &Figures) -> Done<()> {
        let (name, shown) = match figures.notation {
            Notation::Standard => ("standard", ""),
            Notation::Scientific => ("scientific", ""),
            Notation::Engineering => ("engineering", ""),
            Notation::Compact if figures.is_long => ("compact", "long"),
            Notation::Compact => ("compact", "short"),
        };
        self.put_texts(out, &[("notation", name), ("compactDisplay", shown)])
    }

    fn put_rounding(&mut self, out: ObjectRef, figures: &Figures) -> Done<()> {
        self.put(out, "roundingIncrement", Value::Number(figures.step.into()))?;
        let zeros = if figures.drops_zeros {
            "stripIfInteger"
        } else {
            "auto"
        };
        let words = [
            ("roundingMode", figures.rounding),
            ("roundingPriority", figures.priority),
            ("trailingZeroDisplay", zeros),
        ];
        self.put_texts(out, &words)
    }

    fn amount(&mut self, value: Value) -> Done<Amount> {
        let value = self.to_primitive(value, crate::run::Hint::Number)?;
        if let Value::Big(big) = value {
            let text = self.heap.in_big(big).in_radix(10);
            if let Some(amount) = Amount::from_text(&text) {
                return Ok(amount);
            }
        }
        if let Value::Text(_) = value {
            let text = self.letters(value)?.text();
            if let Some(amount) = Amount::from_text(&text) {
                return Ok(amount);
            }
        }
        let number = self.to_number(value)?;
        Ok(amount_of(number))
    }

    fn figures_and_amount(&mut self, call: &Call, place: usize) -> Done<(Figures, Amount)> {
        let Speaker::Figures(figures) = self.this_speaker(call.this, Known::SpokenNumbers)? else {
            return Err(self.bad_tag());
        };
        let value = self.argument(call, place);
        Ok((figures, self.amount(value)?))
    }

    fn figures_range(&mut self, call: &Call) -> Done<Sourced> {
        self.this_speaker(call.this, Known::SpokenNumbers)?;
        if (0..2).any(|place| self.argument(call, place) == Value::Undefined) {
            return Err(self.wrong("This needs two numbers"));
        }
        let (figures, start) = self.figures_and_amount(call, 0)?;
        let (_, end) = self.figures_and_amount(call, 1)?;
        if start.size == Size::Unknown || end.size == Size::Unknown {
            return Err(self.out_of_range("The number is not valid"));
        }
        Ok(ranged(&figures.say(&start), &figures.say(&end)))
    }

    pub fn say_number(&mut self, value: Value, tags: Value, options: Value) -> Done<Value> {
        let figures = self.figures_for(tags, options)?;
        let amount = self.amount(value)?;
        Ok(self.heap.str(&joined(&figures.say(&amount))))
    }

    fn plural(&mut self, call: &Call, place: usize) -> Done<(&'static str, Amount)> {
        let Speaker::Plural(figures, is_order) =
            self.this_speaker(call.this, Known::SpokenPlurals)?
        else {
            return Err(self.bad_tag());
        };
        let value = self.argument(call, place);
        let amount = self.amount(value)?;
        Ok((figures.plural(&amount, is_order), amount))
    }

    fn own_minutes(&self) -> i32 {
        numbers::to_i32(self.zone / 60_000.0)
    }

    pub fn days_for(
        &mut self,
        tags: Value,
        options: Value,
        needs: Needs,
        defaults: Needs,
    ) -> Done<Days> {
        let options = match options {
            Value::Undefined => Value::Undefined,
            options => Value::Object(self.to_object(options)?),
        };
        let all = self.tags_in(tags)?;
        self.choice(options, "localeMatcher", MATCHERS, "best fit")?;
        let (tongue, tag) = self.chosen(&all);
        match self.text_option(options, "calendar")? {
            Some(text) if !is_type(&text) => return Err(self.out_of_range("Invalid calendar")),
            _ => {}
        }
        self.numbering(options)?;
        let half = self.flag(options, "hour12")?;
        let asked = self.choice(options, "hourCycle", CYCLES, "")?;
        let zone = match self.text_option(options, "timeZone")? {
            None => Zone::Own,
            Some(name) => {
                let Some(zone) = Zone::named(&name) else {
                    let text = format!("Invalid time zone specified: {name}");
                    return Err(self.out_of_range(&text));
                };
                zone
            }
        };
        let mut shape = Shape {
            weekday: self.choice(options, "weekday", TEXT_STYLES, "")?,
            era: self.choice(options, "era", TEXT_STYLES, "")?,
            year: self.choice(options, "year", DIGITS, "")?,
            month: self.choice(options, "month", MONTHS, "")?,
            day: self.choice(options, "day", DIGITS, "")?,
            period: self.choice(options, "dayPeriod", TEXT_STYLES, "")?,
            hour: self.choice(options, "hour", DIGITS, "")?,
            minute: self.choice(options, "minute", DIGITS, "")?,
            second: self.choice(options, "second", DIGITS, "")?,
            parts: self
                .count(options, "fractionalSecondDigits", (1, 3))?
                .unwrap_or(0),
            zone: self.choice(options, "timeZoneName", ZONE_NAMES, "")?,
        };
        self.choice(options, "formatMatcher", &["basic", "best fit"], "best fit")?;
        let date_style = self.choice(options, "dateStyle", STYLES, "")?;
        let time_style = self.choice(options, "timeStyle", STYLES, "")?;
        let has_day = [shape.weekday, shape.year, shape.month, shape.day]
            .iter()
            .any(|part| !part.is_empty());
        let has_time = [shape.period, shape.hour, shape.minute, shape.second]
            .iter()
            .any(|part| !part.is_empty())
            || shape.parts > 0;
        let has_style = !date_style.is_empty() || !time_style.is_empty();
        if has_style {
            let has_more = !shape.era.is_empty() || !shape.zone.is_empty();
            if has_day || has_time || has_more {
                return Err(self.wrong("A style can not be used with single parts"));
            }
            let is_wrong = needs == Needs::Day && !time_style.is_empty()
                || needs == Needs::Time && !date_style.is_empty();
            if is_wrong {
                return Err(self.wrong("This style does not fit here"));
            }
        }
        let has_any = has_style
            || match needs {
                Needs::Day => has_day,
                Needs::Time => has_time,
                Needs::Any => has_day || has_time,
            };
        if !has_any {
            if defaults != Needs::Time {
                (shape.year, shape.month, shape.day) = ("numeric", "numeric", "numeric");
            }
            if defaults != Needs::Day {
                (shape.hour, shape.minute, shape.second) = ("numeric", "numeric", "numeric");
            }
        }
        let named = all.first().and_then(|tag| tag.key("hc"));
        let named = CYCLES.iter().find(|cycle| Some(**cycle) == named);
        let is_ours = half.unwrap_or(tongue.is_half);
        let cycle = match (half, asked, named) {
            (None, "", Some(named)) => named,
            (None, asked, _) if !asked.is_empty() => asked,
            _ if is_ours => "h12",
            _ => "h23",
        };
        let mut days = Days {
            tongue,
            tag,
            zone,
            shape,
            date_style,
            time_style,
            cycle,
        };
        days.styled();
        Ok(days)
    }

    fn moment(&mut self, value: Value) -> Done<f64> {
        let time = match value {
            Value::Undefined => (self.clock)(self),
            Value::Object(object) => match self.heap.object(object).kind {
                Kind::Date(time) => time,
                _ => self.to_number(value)?,
            },
            value => self.to_number(value)?,
        };
        let time = dates::clip(time);
        if time.is_nan() {
            return Err(self.out_of_range("Invalid time value"));
        }
        Ok(time)
    }

    fn day_parts(&mut self, own: Value, value: Value) -> Done<Vec<Part>> {
        let Speaker::Days(days) = self.this_speaker(own, Known::SpokenDays)? else {
            return Err(self.bad_tag());
        };
        let time = self.moment(value)?;
        Ok(days.say(time, self.own_minutes()))
    }

    pub fn say_day(&mut self, time: f64, days: &Days) -> Value {
        let text = joined(&days.say(time, self.own_minutes()));
        self.heap.str(&text)
    }

    fn days_range(&mut self, call: &Call) -> Done<Sourced> {
        self.this_speaker(call.this, Known::SpokenDays)?;
        let (start, end) = (self.argument(call, 0), self.argument(call, 1));
        if start == Value::Undefined || end == Value::Undefined {
            return Err(self.wrong("This needs two dates"));
        }
        let start = self.day_parts(call.this, start)?;
        let end = self.day_parts(call.this, end)?;
        Ok(ranged(&start, &end))
    }

    fn compare_by(&mut self, one: Value, two: Value, order: &Order) -> Done<Value> {
        let one = self.letters(one)?;
        let two = self.letters(two)?;
        let found = super::global::compare_by(&one, &two, order);
        Ok(Value::Number(f64::from(found as i8)))
    }

    pub fn compare_in(&mut self, call: &Call, one: Value, two: Value) -> Done<Value> {
        let (tags, options) = (self.argument(call, 1), self.argument(call, 2));
        if tags == Value::Undefined && options == Value::Undefined {
            return self.compare_by(one, two, &super::global::PLAIN_ORDER);
        }
        let own = self.known(Known::SpokenOrder);
        let class = self.get(Value::Object(own), names::CONSTRUCTOR)?;
        let made = self.make(class, &[tags, options])?;
        match self.this_speaker(made, Known::SpokenOrder)? {
            Speaker::Order(order) => self.compare_by(one, two, &order),
            _ => Ok(Value::Undefined),
        }
    }

    fn distance(&mut self, call: &Call) -> Done<Vec<(Part, &'static str)>> {
        let Speaker::Distance(figures, style, is_auto) =
            self.this_speaker(call.this, Known::SpokenDistance)?
        else {
            return Err(self.bad_tag());
        };
        let value = self.argument(call, 0);
        let away = self.to_number(value)?;
        let unit = self.argument(call, 1);
        let unit = self.letters(unit)?.text();
        let single = unit.strip_suffix('s').unwrap_or(&unit);
        let Some(unit) = SPANS.iter().position(|known| *known == single) else {
            return Err(self.out_of_range("Invalid unit argument for format()"));
        };
        if !away.is_finite() {
            return Err(self.out_of_range("The number must be finite"));
        }
        let is_ours = figures.tongue.tag == "vi";
        let is_back = away.is_sign_negative();
        if is_auto && let Some(words) = near_words(is_ours, unit, away, is_back) {
            return Ok(Vec::from([(("literal", words), "")]));
        }
        let amount = amount_of(away.abs());
        let number = figures.say(&amount);
        let is_one = figures.plural(&amount, false) == "one";
        let name = span_words(is_ours, style, unit, is_one);
        let (before, after) = match (is_ours, is_back) {
            (true, true) => ("", format!(" {name} trước")),
            (true, false) => ("sau ", format!(" {name} nữa")),
            (false, true) => ("", format!(" {name} ago")),
            (false, false) => ("in ", format!(" {name}")),
        };
        let mut all: Vec<(Part, &'static str)> = Vec::new();
        if !before.is_empty() {
            all.push((("literal", before.into()), ""));
        }
        all.extend(number.into_iter().map(|part| (part, SPANS[unit])));
        all.push((("literal", after), ""));
        Ok(all)
    }

    fn joined_list(&mut self, call: &Call) -> Done<Vec<Part>> {
        let Speaker::List(tongue, _, kind, style) =
            self.this_speaker(call.this, Known::SpokenList)?
        else {
            return Err(self.bad_tag());
        };
        let mut all: Vec<String> = Vec::new();
        let given = self.argument(call, 0);
        if given != Value::Undefined {
            self.each(given, |engine, value| {
                if !matches!(value, Value::Text(_)) {
                    return Err(engine.wrong("The list must hold only texts"));
                }
                all.push(engine.letters(value)?.text());
                Ok(true)
            })?;
        }
        let word = match (kind, style) {
            ("unit", "long") if tongue.tag == "es" => "y",
            ("unit", _) => "",
            ("disjunction", _) => tongue.and_or[1],
            (_, "short") if tongue.tag == "en" => "&",
            (_, "narrow") if tongue.tag == "en" => "",
            _ => tongue.and_or[0],
        };
        let is_tight = tongue.comma == "、";
        let comma = if kind == "unit" && style == "narrow" {
            " "
        } else {
            tongue.comma
        };
        let last = match word {
            "" => comma.into(),
            word if is_tight => word.into(),
            word if tongue.has_last_comma && all.len() > 2 => format!("{comma}{word} "),
            word => format!(" {word} "),
        };
        let mut parts = Vec::new();
        let size = all.len();
        for (place, text) in all.into_iter().enumerate() {
            if place > 0 {
                let mark = if place + 1 == size { &last } else { comma };
                parts.push(("literal", mark.into()));
            }
            parts.push(("element", text));
        }
        Ok(parts)
    }

    fn segments(&mut self, given: Value, kind: &str) -> Done<Value> {
        let text = self.letters(given)?;
        let list = self.array(Vec::new());
        let Value::Object(object) = list else {
            return Ok(list);
        };
        for (start, end, is_word) in super::cuts::cuts(&text, kind) {
            self.count_step()?;
            let piece = text.part(start..end);
            let piece = self.heap.text(piece);
            let segment = self.new_object();
            self.put(segment, "segment", piece)?;
            let index = Value::Number(numbers::from_usize(start));
            self.put(segment, "index", index)?;
            self.put(segment, "input", given)?;
            if kind == "word" {
                self.put(segment, "isWordLike", Value::Bool(is_word))?;
            }
            self.append(object, Value::Object(segment));
        }
        self.add_methods(object, CONTAINING);
        Ok(list)
    }
}

fn amount_of(number: f64) -> Amount {
    let is_negative = number.is_sign_negative() && !number.is_nan();
    if number.is_nan() {
        return Amount {
            is_negative,
            size: Size::Unknown,
        };
    }
    if number.is_infinite() {
        return Amount {
            is_negative,
            size: Size::Endless,
        };
    }
    let text = format!("{:e}", number.abs());
    let Amount { size, .. } = Amount::from_text(&text).unwrap_or(Amount {
        is_negative,
        size: Size::Unknown,
    });
    Amount { is_negative, size }
}
