use super::steps::are_equal;
use super::{Done, Engine, Mistake};
use crate::big::Big;
use crate::code::Op;
use crate::heap::{TextRef, Value};
use crate::letters::Builder;
use crate::names;
use crate::numbers;
use crate::object::Kind;
use alloc::rc::Rc;
use choscormobile_math as math;
use core::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    Any,
    Number,
    Text,
}

#[must_use]
pub fn rest(one: f64, two: f64) -> f64 {
    if two == 0.0 || !one.is_finite() || two.is_nan() {
        return f64::NAN;
    }
    if two.is_infinite() || one == 0.0 {
        return one;
    }
    let result = one % two;
    if result == 0.0 && one.is_sign_negative() {
        -0.0
    } else {
        result
    }
}

#[must_use]
pub fn power(base: f64, exponent: f64) -> f64 {
    if exponent.is_nan() || base.abs() == 1.0 && exponent.is_infinite() {
        return f64::NAN;
    }
    math::power(base, exponent)
}

fn on_numbers(op: Op, one: f64, two: f64) -> f64 {
    let whole =
        |work: fn(i32, i32) -> i32| f64::from(work(numbers::to_i32(one), numbers::to_i32(two)));
    let shift = numbers::to_u32(two) & 31;
    match op {
        Op::Add => one + two,
        Op::Subtract => one - two,
        Op::Multiply => one * two,
        Op::Divide => one / two,
        Op::Rest => rest(one, two),
        Op::Power => power(one, two),
        Op::BitAnd => whole(|one, two| one & two),
        Op::BitOr => whole(|one, two| one | two),
        Op::BitXor => whole(|one, two| one ^ two),
        Op::ShiftLeft => f64::from(numbers::to_i32(one) << shift),
        Op::ShiftRight => f64::from(numbers::to_i32(one) >> shift),
        _ => f64::from(numbers::to_u32(one) >> shift),
    }
}

impl Engine {
    pub(crate) fn add(&mut self, one: Value, two: Value) -> Done<Value> {
        if let (Value::Text(one), Value::Text(two)) = (one, two) {
            return self.join(one, two);
        }
        let one = self.to_primitive(one, Hint::Any)?;
        let two = self.to_primitive(two, Hint::Any)?;
        if matches!(one, Value::Text(_)) || matches!(two, Value::Text(_)) {
            let one = self.to_text(one)?;
            let two = self.to_text(two)?;
            return self.join(one, two);
        }
        self.calculate(Op::Add, one, two)
    }

    pub fn join(&mut self, one: TextRef, two: TextRef) -> Done<Value> {
        match self.heap.join(one, two) {
            Some(text) => Ok(Value::Text(text)),
            None => Err(self.mistake(Mistake::Range, "Invalid string length")),
        }
    }

    pub(crate) fn concat(&mut self, start: usize) -> Done<Value> {
        let mut all = Builder::default();
        for place in start..self.stack.len() {
            if let Value::Text(text) = self.stack[place] {
                all.push(&self.heap.letters(text));
            }
            if all.len() > crate::heap::MOST_LETTERS {
                return Err(self.mistake(Mistake::Range, "Invalid string length"));
            }
        }
        Ok(self.heap.text(all.finish()))
    }

    pub(crate) fn calculate(&mut self, op: Op, one: Value, two: Value) -> Done<Value> {
        if let (Value::Number(one), Value::Number(two)) = (one, two) {
            return Ok(Value::Number(on_numbers(op, one, two)));
        }
        let one = self.to_numeric(one)?;
        let two = self.to_numeric(two)?;
        match (one, two) {
            (Value::Number(one), Value::Number(two)) => Ok(Value::Number(on_numbers(op, one, two))),
            (Value::Big(one), Value::Big(two)) => {
                let (one, two) = (self.heap.in_big(one), self.heap.in_big(two));
                self.on_bigs(op, &one, &two)
            }
            _ => {
                let text = "Cannot mix BigInt and other types, use explicit conversions";
                Err(self.mistake(Mistake::Type, text))
            }
        }
    }

    fn on_bigs(&mut self, op: Op, one: &Rc<Big>, two: &Rc<Big>) -> Done<Value> {
        let value = match op {
            Op::Add => Some(one.plus(two)),
            Op::Subtract => Some(one.minus(two)),
            Op::Multiply if one.size() + two.size() > MOST_BIG_PARTS => None,
            Op::Multiply => Some(one.times(two)),
            Op::Divide | Op::Rest => {
                let Some((quotient, rest)) = one.divided(two) else {
                    return Err(self.mistake(Mistake::Range, "Division by zero"));
                };
                Some(if op == Op::Divide { quotient } else { rest })
            }
            Op::Power => {
                if two.is_negative() {
                    let text = "Exponent must be non-negative";
                    return Err(self.mistake(Mistake::Range, text));
                }
                one.power(two, MOST_BIG_PARTS)
            }
            Op::BitAnd => Some(one.bits(two, |one, two| one & two)),
            Op::BitOr => Some(one.bits(two, |one, two| one | two)),
            Op::BitXor => Some(one.bits(two, |one, two| one ^ two)),
            Op::ShiftLeft => one.shifted(two, false, MOST_BIG_PARTS),
            Op::ShiftRight => one.shifted(two, true, MOST_BIG_PARTS),
            _ => {
                let text = "BigInts have no unsigned right shift, use >> instead";
                return Err(self.mistake(Mistake::Type, text));
            }
        };
        match value {
            Some(value) => Ok(self.heap.big(value)),
            None => Err(self.mistake(Mistake::Range, "Maximum BigInt size exceeded")),
        }
    }

    pub(crate) fn step_value(&mut self, value: Value, is_up: bool) -> Done<Value> {
        self.change_sign(if is_up { Op::Up } else { Op::Down }, value)
    }

    pub(crate) fn change_sign(&mut self, op: Op, value: Value) -> Done<Value> {
        let value = self.to_numeric(value)?;
        if let Value::Big(big) = value {
            let big = self.heap.in_big(big);
            let one = Big::from_i64(1);
            let result = match op {
                Op::Minus => big.negated(),
                Op::BitNot => big.negated().minus(&one),
                Op::Up => big.plus(&one),
                _ => big.minus(&one),
            };
            return Ok(self.heap.big(result));
        }
        let number = self.to_number(value)?;
        Ok(Value::Number(match op {
            Op::Minus => -number,
            Op::BitNot => f64::from(!numbers::to_i32(number)),
            Op::Up => number + 1.0,
            _ => number - 1.0,
        }))
    }

    pub(crate) fn compare(
        &mut self,
        one: Value,
        two: Value,
        is_left_first: bool,
    ) -> Done<Option<bool>> {
        let (one, two) = if is_left_first {
            let one = self.to_primitive(one, Hint::Number)?;
            (one, self.to_primitive(two, Hint::Number)?)
        } else {
            let two = self.to_primitive(two, Hint::Number)?;
            (self.to_primitive(one, Hint::Number)?, two)
        };
        if let (Value::Text(one), Value::Text(two)) = (one, two) {
            let is_less = self.heap.letters(one) < self.heap.letters(two);
            return Ok(Some(is_less));
        }
        let order = match (one, two) {
            (Value::Big(big), Value::Text(text)) => {
                let big = self.heap.in_big(big);
                let text = self.heap.letters(text);
                Big::parse(&text).map(|other| big.order(&other))
            }
            (Value::Text(text), Value::Big(big)) => {
                let big = self.heap.in_big(big);
                let text = self.heap.letters(text);
                Big::parse(&text).map(|other| other.order(&big))
            }
            _ => {
                let one = self.to_numeric(one)?;
                let two = self.to_numeric(two)?;
                self.numeric_order(one, two)
            }
        };
        Ok(order.map(|order| order == Ordering::Less))
    }

    fn numeric_order(&self, one: Value, two: Value) -> Option<Ordering> {
        match (one, two) {
            (Value::Number(one), Value::Number(two)) => one.partial_cmp(&two),
            (Value::Big(one), Value::Big(two)) => {
                Some(self.heap.in_big(one).order(&self.heap.in_big(two)))
            }
            (Value::Big(big), Value::Number(number)) => self.heap.in_big(big).order_with(number),
            (Value::Number(number), Value::Big(big)) => self
                .heap
                .in_big(big)
                .order_with(number)
                .map(Ordering::reverse),
            _ => None,
        }
    }

    pub fn are_same(&mut self, one: Value, two: Value) -> bool {
        match (one, two) {
            (Value::Number(one), Value::Number(two)) => are_equal(one, two),
            (Value::Text(one), Value::Text(two)) => self.are_same_texts(one, two),
            (Value::Big(one), Value::Big(two)) => {
                self.heap.in_big(one).order(&self.heap.in_big(two)) == Ordering::Equal
            }
            _ => one == two,
        }
    }

    fn are_same_texts(&mut self, one: TextRef, two: TextRef) -> bool {
        match self.heap.are_same(one, two) {
            Some(result) => result,
            None => self.heap.letters(one) == self.heap.letters(two),
        }
    }

    pub fn is_same_value(&mut self, one: Value, two: Value) -> bool {
        if let (Value::Number(one), Value::Number(two)) = (one, two) {
            return one.is_nan() && two.is_nan()
                || are_equal(one, two) && one.is_sign_negative() == two.is_sign_negative();
        }
        self.are_same(one, two)
    }

    pub fn is_same_or_zero(&mut self, one: Value, two: Value) -> bool {
        if let (Value::Number(one), Value::Number(two)) = (one, two) {
            return one.is_nan() && two.is_nan() || are_equal(one, two);
        }
        self.are_same(one, two)
    }

    pub(crate) fn are_alike(&mut self, one: Value, two: Value) -> Done<bool> {
        Ok(match (one, two) {
            (Value::Undefined | Value::Null, Value::Undefined | Value::Null) => true,
            (Value::Undefined | Value::Null, _) | (_, Value::Undefined | Value::Null) => false,
            (Value::Bool(value), _) if !matches!(two, Value::Bool(_)) => {
                let one = Value::Number(u8::from(value).into());
                return self.are_alike(one, two);
            }
            (_, Value::Bool(value)) if !matches!(one, Value::Bool(_)) => {
                let two = Value::Number(u8::from(value).into());
                return self.are_alike(one, two);
            }
            (Value::Object(_), Value::Object(_)) => one == two,
            (Value::Object(_), _) => {
                let one = self.to_primitive(one, Hint::Any)?;
                return self.are_alike(one, two);
            }
            (_, Value::Object(_)) => {
                let two = self.to_primitive(two, Hint::Any)?;
                return self.are_alike(one, two);
            }
            (Value::Number(one), Value::Text(_)) => are_equal(one, self.to_number(two)?),
            (Value::Text(_), Value::Number(two)) => are_equal(self.to_number(one)?, two),
            (Value::Big(big), Value::Text(text)) | (Value::Text(text), Value::Big(big)) => {
                let text = self.heap.letters(text);
                let big = self.heap.in_big(big);
                Big::parse(&text).is_some_and(|other| big.order(&other) == Ordering::Equal)
            }
            (Value::Big(_), Value::Number(_)) | (Value::Number(_), Value::Big(_)) => {
                self.numeric_order(one, two) == Some(Ordering::Equal)
            }
            _ => self.are_same(one, two),
        })
    }

    pub fn is_instance(&mut self, value: Value, class: Value) -> Done<bool> {
        let Value::Object(_) = class else {
            let text = "Right-hand side of 'instanceof' is not an object";
            return Err(self.mistake(Mistake::Type, text));
        };
        let method = self.get(class, names::HAS_INSTANCE)?;
        if !method.is_nothing() {
            let result = self.call(method, class, &[value])?;
            return Ok(self.is_true(result));
        }
        if !self.is_callable(class) {
            let text = "Right-hand side of 'instanceof' is not callable";
            return Err(self.mistake(Mistake::Type, text));
        }
        self.is_plain_instance(value, class)
    }

    pub fn is_plain_instance(&mut self, value: Value, class: Value) -> Done<bool> {
        if !self.is_callable(class) {
            return Ok(false);
        }
        if let Value::Object(object) = class
            && let Kind::Bound(bound) = &self.heap.object(object).kind
        {
            let target = Value::Object(bound.target);
            return self.is_instance(value, target);
        }
        let Value::Object(mut object) = value else {
            return Ok(false);
        };
        let Value::Object(wanted) = self.get(class, names::PROTOTYPE)? else {
            let text = "Function has non-object prototype in instanceof check";
            return Err(self.mistake(Mistake::Type, text));
        };
        while let Some(parent) = self.prototype(object)? {
            if parent == wanted {
                return Ok(true);
            }
            object = parent;
        }
        Ok(false)
    }
}

const MOST_BIG_PARTS: usize = 1 << 15;
