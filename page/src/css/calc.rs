use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;

use choscormobile_math as math;

use super::tokens::{Cursor, Token};
use super::values::{Kind, Scale, Unit};

const DEEPEST: u8 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Sum,
    Product,
    Least,
    Most,
    Clamp,
    Invert,
    Negate,
    Round(Rounding),
    Modulo,
    Remainder,
    Absolute,
    Sign,
    Sine,
    Cosine,
    Tangent,
    ArcSine,
    ArcCosine,
    ArcTangent,
    ArcTangentOf,
    Power,
    Root,
    Distance,
    Logarithm,
    Exponential,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    Nearest,
    Up,
    Down,
    ToZero,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Math {
    Leaf(f32, Unit),
    Node(Operation, Box<[Self]>),
}

impl Math {
    fn node(operation: Operation, parts: impl IntoIterator<Item = Self>) -> Self {
        Self::Node(operation, parts.into_iter().collect())
    }

    #[must_use]
    pub fn less_than_whole(part: Self) -> Self {
        let whole = Self::Leaf(100.0, Unit::Percent);
        Self::node(
            Operation::Sum,
            [whole, Self::node(Operation::Negate, [part])],
        )
    }

    #[must_use]
    pub fn value(&self, scale: &Scale, basis: f32) -> f32 {
        match self {
            Self::Leaf(value, Unit::Percent) => value * basis / 100.0,
            Self::Leaf(value, unit) => value * scale.of(*unit),
            Self::Node(operation, parts) => {
                let parts: Vec<f32> = parts.iter().map(|part| part.value(scale, basis)).collect();
                calculate(*operation, &parts)
            }
        }
    }

    #[must_use]
    pub fn fixed(&self, scale: &Scale) -> Self {
        match self {
            Self::Leaf(_, Unit::Percent) => self.clone(),
            Self::Leaf(value, unit) => Self::Leaf(value * scale.of(*unit), Unit::Px),
            Self::Node(operation, parts) => {
                Self::node(*operation, parts.iter().map(|part| part.fixed(scale)))
            }
        }
    }

    #[must_use]
    pub fn has_share(&self) -> bool {
        match self {
            Self::Leaf(_, unit) => *unit == Unit::Percent,
            Self::Node(_, parts) => parts.iter().any(Self::has_share),
        }
    }

    #[must_use]
    pub fn line(&self, scale: &Scale) -> Option<(f32, f32)> {
        if !self.has_share() {
            return Some((self.value(scale, 0.0), 0.0));
        }
        match self {
            Self::Leaf(value, _) => Some((0.0, *value)),
            Self::Node(Operation::Sum, parts) => {
                parts.iter().try_fold((0.0, 0.0), |(px, share), part| {
                    let (more, more_share) = part.line(scale)?;
                    Some((px + more, share + more_share))
                })
            }
            Self::Node(Operation::Negate, parts) => {
                let (px, share) = parts.first()?.line(scale)?;
                Some((-px, -share))
            }
            Self::Node(Operation::Product, parts) => {
                let mut factor = 1.0;
                let mut line = None;
                for part in parts {
                    if part.has_share() {
                        if line.is_some() {
                            return None;
                        }
                        line = Some(part.line(scale)?);
                    } else {
                        factor *= part.value(scale, 0.0);
                    }
                }
                line.map(|(px, share)| (px * factor, share * factor))
            }
            Self::Node(..) => None,
        }
    }
}

#[expect(clippy::cast_possible_truncation)]
fn through(value: f32, change: fn(f64) -> f64) -> f32 {
    change(f64::from(value)) as f32
}

#[expect(clippy::cast_possible_truncation)]
fn through_both(one: f32, two: f32, change: fn(f64, f64) -> f64) -> f32 {
    change(f64::from(one), f64::from(two)) as f32
}

fn in_degrees(value: f32, change: fn(f64) -> f64) -> f32 {
    through(value, change).to_degrees()
}

fn round_to(rounding: Rounding, value: f32, step: f32) -> f32 {
    if step == 0.0 {
        return f32::NAN;
    }
    let steps = value / step;
    let whole = match rounding {
        Rounding::Nearest => through(steps + 0.5, math::floor),
        Rounding::Up => through(steps, math::ceil),
        Rounding::Down => through(steps, math::floor),
        Rounding::ToZero => through(steps, math::truncate),
    };
    whole * step
}

fn calculate(operation: Operation, parts: &[f32]) -> f32 {
    let first = parts.first().copied().unwrap_or(0.0);
    let second = parts.get(1).copied();
    let of_two = |change| through_both(first, second.unwrap_or(0.0), change);
    match operation {
        Operation::Sum => parts.iter().sum(),
        Operation::Product => parts.iter().product(),
        Operation::Least => parts.iter().copied().fold(f32::INFINITY, f32::min),
        Operation::Most => parts.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        Operation::Clamp => {
            let most = parts.get(2).copied().unwrap_or(f32::INFINITY);
            second.unwrap_or(first).min(most).max(first)
        }
        Operation::Invert => 1.0 / first,
        Operation::Negate => -first,
        Operation::Round(rounding) => round_to(rounding, first, second.unwrap_or(1.0)),
        Operation::Modulo => {
            let step = second.unwrap_or(1.0);
            first - round_to(Rounding::Down, first, step)
        }
        Operation::Remainder => first % second.unwrap_or(1.0),
        Operation::Absolute => first.abs(),
        Operation::Sign if first == 0.0 => first,
        Operation::Sign => 1.0_f32.copysign(first),
        Operation::Sine => through(first.to_radians(), math::sine),
        Operation::Cosine => through(first.to_radians(), math::cosine),
        Operation::Tangent => through(first.to_radians(), math::tangent),
        Operation::ArcSine => in_degrees(first, math::arc_sine),
        Operation::ArcCosine => in_degrees(first, math::arc_cosine),
        Operation::ArcTangent => in_degrees(first, math::arc_tangent),
        Operation::ArcTangentOf => of_two(math::arc_tangent_of).to_degrees(),
        Operation::Power => of_two(math::power),
        Operation::Root => through(first, math::square_root),
        Operation::Distance => parts
            .iter()
            .fold(0.0, |sum, part| through_both(sum, *part, math::hypotenuse)),
        Operation::Logarithm => {
            let base = second.map_or(1.0, |base| through(base, math::ln));
            through(first, math::ln) / base
        }
        Operation::Exponential => through(first, math::exp),
    }
}

type Typed = (Math, Kind);

const fn common(one: Kind, two: Kind) -> Option<Kind> {
    match (one, two) {
        (Kind::Share, Kind::Length) | (Kind::Length, Kind::Share) => Some(Kind::Length),
        _ if one as u8 == two as u8 => Some(one),
        _ => None,
    }
}

#[must_use]
pub fn is_math(name: &str) -> bool {
    let known = [
        "calc",
        "-webkit-calc",
        "-moz-calc",
        "min",
        "max",
        "clamp",
        "round",
        "mod",
        "rem",
        "abs",
        "sign",
        "sin",
        "cos",
        "tan",
        "asin",
        "acos",
        "atan",
        "atan2",
        "pow",
        "sqrt",
        "hypot",
        "log",
        "exp",
    ];
    known.iter().any(|known| known.eq_ignore_ascii_case(name))
}

pub fn read(name: &str, inside: Cursor<'_>) -> Option<(Rc<Math>, Kind)> {
    let (math, kind) = function(name, inside, DEEPEST)?;
    Some((Rc::new(math), kind))
}

fn function(name: &str, mut inside: Cursor<'_>, depth: u8) -> Option<Typed> {
    let depth = depth.checked_sub(1)?;
    let name = name.to_ascii_lowercase();
    let mut rounding = Rounding::Nearest;
    if name == "round" {
        let found = [
            ("nearest", Rounding::Nearest),
            ("up", Rounding::Up),
            ("down", Rounding::Down),
            ("to-zero", Rounding::ToZero),
        ];
        for (word, known) in found {
            if inside.eat_word(word) {
                rounding = known;
                inside.eat(',').then_some(())?;
            }
        }
    }
    let operation = match name.as_str() {
        "calc" | "-webkit-calc" | "-moz-calc" => {
            let sum = sum(&mut inside, depth)?;
            return inside.is_finished().then_some(sum);
        }
        "min" => Operation::Least,
        "max" => Operation::Most,
        "clamp" => Operation::Clamp,
        "round" => Operation::Round(rounding),
        "mod" => Operation::Modulo,
        "rem" => Operation::Remainder,
        "abs" => Operation::Absolute,
        "sign" => Operation::Sign,
        "sin" => Operation::Sine,
        "cos" => Operation::Cosine,
        "tan" => Operation::Tangent,
        "asin" => Operation::ArcSine,
        "acos" => Operation::ArcCosine,
        "atan" => Operation::ArcTangent,
        "atan2" => Operation::ArcTangentOf,
        "pow" => Operation::Power,
        "sqrt" => Operation::Root,
        "hypot" => Operation::Distance,
        "log" => Operation::Logarithm,
        "exp" => Operation::Exponential,
        _ => return None,
    };
    arguments(operation, inside, depth)
}

fn arguments(operation: Operation, inside: Cursor<'_>, depth: u8) -> Option<Typed> {
    let mut parts = Vec::new();
    let mut kind = None;
    for mut part in inside.by_commas() {
        let (math, found) = if operation == Operation::Clamp && part.eat_word("none") {
            let none = if parts.is_empty() {
                f32::NEG_INFINITY
            } else {
                f32::INFINITY
            };
            (Math::Leaf(none, Unit::Number), kind.unwrap_or(Kind::Number))
        } else {
            sum(&mut part, depth)?
        };
        if !part.is_finished() {
            return None;
        }
        kind = Some(match kind {
            None => found,
            Some(known) => common(known, found)?,
        });
        parts.push(math);
    }
    let kind = kind?;
    let wanted = match operation {
        Operation::Clamp => 3..=3,
        Operation::Least | Operation::Most | Operation::Distance => 1..=usize::MAX,
        Operation::Round(_) | Operation::Logarithm => 1..=2,
        Operation::Modulo | Operation::Remainder | Operation::ArcTangentOf | Operation::Power => {
            2..=2
        }
        _ => 1..=1,
    };
    if !wanted.contains(&parts.len()) {
        return None;
    }
    let takes_number = matches!(
        operation,
        Operation::ArcSine
            | Operation::ArcCosine
            | Operation::ArcTangent
            | Operation::Power
            | Operation::Root
            | Operation::Logarithm
            | Operation::Exponential
    );
    if takes_number && kind != Kind::Number {
        return None;
    }
    let kind = match operation {
        Operation::ArcSine
        | Operation::ArcCosine
        | Operation::ArcTangent
        | Operation::ArcTangentOf => Kind::Angle,
        Operation::Sign => Kind::Number,
        Operation::Sine | Operation::Cosine | Operation::Tangent => {
            if kind == Kind::Number {
                let turn = Math::Leaf(1.0_f32.to_degrees(), Unit::Number);
                let angle = Math::node(Operation::Product, parts.into_iter().chain([turn]));
                return Some((Math::node(operation, [angle]), Kind::Number));
            }
            (kind == Kind::Angle).then_some(Kind::Number)?
        }
        _ => kind,
    };
    Some((Math::Node(operation, parts.into()), kind))
}

fn sum(cursor: &mut Cursor<'_>, depth: u8) -> Option<Typed> {
    let (first, mut kind) = product(cursor, depth)?;
    let mut parts = Vec::from([first]);
    loop {
        let mut ahead = *cursor;
        if ahead.token() != Some(Token::Space) {
            break;
        }
        let is_minus = match ahead.token() {
            Some(Token::Mark('+')) => false,
            Some(Token::Mark('-')) => true,
            _ => break,
        };
        if ahead.token() != Some(Token::Space) {
            return None;
        }
        *cursor = ahead;
        let (part, found) = product(cursor, depth)?;
        kind = common(kind, found)?;
        parts.push(if is_minus {
            Math::node(Operation::Negate, [part])
        } else {
            part
        });
    }
    if parts.len() == 1 {
        return Some((parts.pop()?, kind));
    }
    Some((Math::Node(Operation::Sum, parts.into()), kind))
}

fn product(cursor: &mut Cursor<'_>, depth: u8) -> Option<Typed> {
    let (first, mut kind) = leaf(cursor, depth)?;
    let mut parts = Vec::from([first]);
    loop {
        if cursor.eat('*') {
            let (part, found) = leaf(cursor, depth)?;
            kind = match (kind, found) {
                (Kind::Number, kind) | (kind, Kind::Number) => kind,
                _ => return None,
            };
            parts.push(part);
        } else if cursor.eat('/') {
            let (part, found) = leaf(cursor, depth)?;
            if found != Kind::Number {
                kind = (common(kind, found)? as u8 == found as u8).then_some(Kind::Number)?;
            }
            parts.push(Math::node(Operation::Invert, [part]));
        } else {
            break;
        }
    }
    if parts.len() == 1 {
        return Some((parts.pop()?, kind));
    }
    Some((Math::Node(Operation::Product, parts.into()), kind))
}

fn leaf(cursor: &mut Cursor<'_>, depth: u8) -> Option<Typed> {
    let number = |value: f32| Some((Math::Leaf(value, Unit::Number), Kind::Number));
    match cursor.solid()? {
        Token::Number(value, _) => number(value),
        Token::Percent(value) => Some((Math::Leaf(value, Unit::Percent), Kind::Share)),
        Token::Measure(value, unit) => {
            let (factor, unit) = Unit::read(&unit)?;
            Some((Math::Leaf(value * factor, unit), unit.kind()))
        }
        Token::Open('(') => {
            let depth = depth.checked_sub(1)?;
            let mut inside = cursor.inside('(');
            let sum = sum(&mut inside, depth)?;
            inside.is_finished().then_some(sum)
        }
        Token::Function(name) => function(&name, cursor.inside('('), depth),
        Token::Word(word) => match &*word.to_ascii_lowercase() {
            "pi" => number(core::f32::consts::PI),
            "e" => number(core::f32::consts::E),
            "infinity" => number(f32::INFINITY),
            "-infinity" => number(f32::NEG_INFINITY),
            "nan" => number(f32::NAN),
            _ => None,
        },
        _ => None,
    }
}
