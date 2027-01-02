use crate::letters::Letters;
use crate::numbers;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use choscormobile_math as math;
use core::cmp::Ordering;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Big {
    is_negative: bool,
    parts: Vec<u32>,
}

#[expect(clippy::cast_possible_truncation)]
const fn halves(value: u64) -> (u32, u32) {
    (value as u32, (value >> 32) as u32)
}

fn trim(parts: &mut Vec<u32>) {
    while parts.last() == Some(&0) {
        parts.pop();
    }
}

fn order(one: &[u32], two: &[u32]) -> Ordering {
    one.len()
        .cmp(&two.len())
        .then_with(|| one.iter().rev().cmp(two.iter().rev()))
}

fn sum(one: &[u32], two: &[u32]) -> Vec<u32> {
    let (long, short) = if one.len() >= two.len() {
        (one, two)
    } else {
        (two, one)
    };
    let mut carry = 0;
    let mut all = Vec::with_capacity(long.len() + 1);
    for (place, part) in long.iter().enumerate() {
        let other = short.get(place).copied().unwrap_or(0);
        let (low, high) = halves(u64::from(*part) + u64::from(other) + carry);
        all.push(low);
        carry = high.into();
    }
    if carry > 0 {
        all.push(1);
    }
    all
}

fn difference(large: &[u32], small: &[u32]) -> Vec<u32> {
    let mut borrow = false;
    let mut all = Vec::with_capacity(large.len());
    for (place, part) in large.iter().enumerate() {
        let other = small.get(place).copied().unwrap_or(0);
        let (value, first) = part.overflowing_sub(other);
        let (value, second) = value.overflowing_sub(borrow.into());
        borrow = first || second;
        all.push(value);
    }
    trim(&mut all);
    all
}

fn divide_small(parts: &[u32], by: u32) -> (Vec<u32>, u32) {
    let mut rest = 0_u64;
    let mut all = vec![0; parts.len()];
    for (place, part) in parts.iter().enumerate().rev() {
        let value = rest << 32 | u64::from(*part);
        all[place] = halves(value / u64::from(by)).0;
        rest = value % u64::from(by);
    }
    trim(&mut all);
    (all, halves(rest).0)
}

fn shift_up(parts: &[u32], bits: u32) -> Vec<u32> {
    let mut all = Vec::with_capacity(parts.len() + 1);
    let mut carry = 0;
    for part in parts {
        let (low, high) = halves(u64::from(*part) << bits);
        all.push(low | carry);
        carry = high;
    }
    all.push(carry);
    all
}

fn divide(one: &[u32], two: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if order(one, two) == Ordering::Less {
        return (Vec::new(), one.to_vec());
    }
    if let [by] = two {
        let (quotient, rest) = divide_small(one, *by);
        return (quotient, if rest == 0 { Vec::new() } else { vec![rest] });
    }
    let bits = two[two.len() - 1].leading_zeros();
    let mut rest = shift_up(one, bits);
    let mut by = shift_up(two, bits);
    trim(&mut by);
    let size = by.len();
    let (top, second) = (u64::from(by[size - 1]), u64::from(by[size - 2]));
    let mut quotient = vec![0; rest.len() - size];
    for place in (0..quotient.len()).rev() {
        let high = u64::from(rest[place + size]) << 32 | u64::from(rest[place + size - 1]);
        let (mut guess, mut left) = (high / top, high % top);
        while guess >> 32 != 0 || guess * second > (left << 32 | u64::from(rest[place + size - 2]))
        {
            guess -= 1;
            left += top;
            if left >> 32 != 0 {
                break;
            }
        }
        let (mut borrow, mut carry) = (0_i64, 0_u64);
        for (step, part) in by.iter().enumerate() {
            let (low, high) = halves(guess * u64::from(*part) + carry);
            carry = high.into();
            let value = i64::from(rest[place + step]) - i64::from(low) + borrow;
            rest[place + step] = halves(value.cast_unsigned()).0;
            borrow = value >> 32;
        }
        let value = i64::from(rest[place + size]) - carry.cast_signed() + borrow;
        rest[place + size] = halves(value.cast_unsigned()).0;
        if value < 0 {
            guess -= 1;
            let mut carry = 0;
            for (step, part) in by.iter().enumerate() {
                let value = u64::from(rest[place + step]) + u64::from(*part) + carry;
                let (low, high) = halves(value);
                rest[place + step] = low;
                carry = high.into();
            }
            rest[place + size] = rest[place + size].wrapping_add(halves(carry).0);
        }
        quotient[place] = halves(guess).0;
    }
    trim(&mut quotient);
    let mut low = Vec::with_capacity(size);
    for place in 0..size {
        let high = rest.get(place + 1).copied().unwrap_or(0);
        let both = u64::from(high) << 32 | u64::from(rest[place]);
        low.push(halves(both >> bits).0);
    }
    trim(&mut low);
    (quotient, low)
}

impl Big {
    fn new(is_negative: bool, mut parts: Vec<u32>) -> Self {
        trim(&mut parts);
        let is_negative = is_negative && !parts.is_empty();
        Self { is_negative, parts }
    }

    #[must_use]
    pub fn from_i64(value: i64) -> Self {
        let mut big = Self::from_u64(value.unsigned_abs());
        big.is_negative = value < 0;
        big
    }

    #[must_use]
    pub fn from_u64(value: u64) -> Self {
        let (low, high) = halves(value);
        Self::new(false, vec![low, high])
    }

    #[must_use]
    pub fn from_f64(value: f64) -> Option<Self> {
        if !value.is_finite() || math::truncate(value).to_bits() != value.to_bits() {
            return (value == 0.0).then(Self::default);
        }
        let bits = value.to_bits();
        let power = i32::try_from(bits >> 52 & 0x7FF).ok()? - 1075;
        if power <= 0 {
            return Some(Self::from_i64(numbers::cut(value)));
        }
        let whole = Self::from_u64(bits & 0xF_FFFF_FFFF_FFFF | 1 << 52);
        let mut big = whole.shift_left(power.unsigned_abs() as usize);
        big.is_negative = value < 0.0;
        Some(big)
    }

    #[must_use]
    pub fn from_literal(letters: &Letters) -> Self {
        let length = letters.len().saturating_sub(1);
        Self::parse(&letters.part(0..length)).unwrap_or_default()
    }

    #[must_use]
    pub fn parse(letters: &Letters) -> Option<Self> {
        let text = letters.text();
        let is_space = |letter| crate::lexer::is_space(letter) || crate::lexer::is_line_end(letter);
        let text = text.trim_matches(is_space);
        let bytes = text.as_bytes();
        let (digits, radix, is_negative) = match bytes {
            [] => return Some(Self::default()),
            [b'0', b'x' | b'X', rest @ ..] => (rest, 16, false),
            [b'0', b'o' | b'O', rest @ ..] => (rest, 8, false),
            [b'0', b'b' | b'B', rest @ ..] => (rest, 2, false),
            [b'-', rest @ ..] => (rest, 10, true),
            [b'+', rest @ ..] => (rest, 10, false),
            _ => (bytes, 10, false),
        };
        if digits.is_empty() {
            return None;
        }
        let mut parts: Vec<u32> = Vec::new();
        for group in digits.chunks(7) {
            let mut value = 0;
            let mut scale = 1;
            for digit in group {
                value = value * radix + char::from(*digit).to_digit(radix)?;
                scale *= radix;
            }
            let mut carry = u64::from(value);
            for part in &mut parts {
                let (low, high) = halves(u64::from(*part) * u64::from(scale) + carry);
                *part = low;
                carry = high.into();
            }
            if carry > 0 {
                parts.push(halves(carry).0);
            }
        }
        Some(Self::new(is_negative, parts))
    }

    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.parts.is_empty()
    }

    #[must_use]
    pub const fn is_negative(&self) -> bool {
        self.is_negative
    }

    #[must_use]
    pub const fn size(&self) -> usize {
        self.parts.len()
    }

    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.parts.len() * 4
    }

    #[must_use]
    pub fn in_radix(&self, radix: u32) -> String {
        if self.parts.is_empty() {
            return "0".into();
        }
        let (mut scale, mut count) = (radix, 1);
        while let Some(next) = scale.checked_mul(radix) {
            scale = next;
            count += 1;
        }
        let mut digits = Vec::new();
        let mut left = self.parts.clone();
        while !left.is_empty() {
            let (next, mut rest) = divide_small(&left, scale);
            left = next;
            for _ in 0..count {
                if left.is_empty() && rest == 0 {
                    break;
                }
                digits.push(char::from_digit(rest % radix, radix).unwrap_or('0'));
                rest /= radix;
            }
        }
        if self.is_negative {
            digits.push('-');
        }
        digits.iter().rev().collect()
    }

    #[must_use]
    pub fn to_f64(&self) -> f64 {
        let bits = self.bit_length();
        if bits == 0 {
            return 0.0;
        }
        if bits > 1024 {
            return if self.is_negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
        let value = if bits <= 64 {
            self.low_u64()
        } else {
            let shift = bits - 64;
            let top = self.shift_right_plain(shift);
            let has_rest = top.shift_left(shift).parts != self.parts;
            top.low_u64() | u64::from(has_rest)
        };
        let bits = i32::try_from(bits).unwrap_or(0);
        let (value, scale) = if value >> 53 == 0 {
            (value, 0)
        } else {
            let spare = 64 - value.leading_zeros() - 53;
            let whole = value >> spare;
            let rest = value & ((1 << spare) - 1);
            let half = 1 << (spare - 1);
            let is_up = rest > half || rest == half && whole & 1 == 1;
            (whole + u64::from(is_up), spare.cast_signed())
        };
        let result = math::scale(numbers::from_u64(value), scale + (bits - 64).max(0));
        if self.is_negative { -result } else { result }
    }

    fn bit_length(&self) -> usize {
        self.parts.last().map_or(0, |last| {
            self.parts.len() * 32 - last.leading_zeros() as usize
        })
    }

    fn low_u64(&self) -> u64 {
        let part = |place: usize| u64::from(self.parts.get(place).copied().unwrap_or(0));
        part(1) << 32 | part(0)
    }

    #[must_use]
    pub fn wrapped(&self) -> u64 {
        let low = self.low_u64();
        if self.is_negative {
            low.wrapping_neg()
        } else {
            low
        }
    }

    #[must_use]
    pub fn negated(&self) -> Self {
        Self::new(!self.is_negative, self.parts.clone())
    }

    #[must_use]
    pub fn plus(&self, other: &Self) -> Self {
        if self.is_negative == other.is_negative {
            return Self::new(self.is_negative, sum(&self.parts, &other.parts));
        }
        match order(&self.parts, &other.parts) {
            Ordering::Equal => Self::default(),
            Ordering::Greater => Self::new(self.is_negative, difference(&self.parts, &other.parts)),
            Ordering::Less => Self::new(other.is_negative, difference(&other.parts, &self.parts)),
        }
    }

    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        self.plus(&other.negated())
    }

    #[must_use]
    pub fn times(&self, other: &Self) -> Self {
        let mut all = vec![0_u32; self.parts.len() + other.parts.len()];
        for (place, one) in self.parts.iter().enumerate() {
            let mut carry = 0;
            for (step, two) in other.parts.iter().enumerate() {
                let old = u64::from(all[place + step]);
                let (low, high) = halves(u64::from(*one) * u64::from(*two) + old + carry);
                all[place + step] = low;
                carry = high.into();
            }
            if let Some(last) = all.get_mut(place + other.parts.len()) {
                *last = halves(carry).0;
            }
        }
        Self::new(self.is_negative != other.is_negative, all)
    }

    #[must_use]
    pub fn divided(&self, by: &Self) -> Option<(Self, Self)> {
        if by.is_zero() {
            return None;
        }
        let (quotient, rest) = divide(&self.parts, &by.parts);
        Some((
            Self::new(self.is_negative != by.is_negative, quotient),
            Self::new(self.is_negative, rest),
        ))
    }

    #[must_use]
    pub fn power(&self, exponent: &Self, most: usize) -> Option<Self> {
        if exponent.is_zero() {
            return Some(Self::from_i64(1));
        }
        if self.is_zero() || self.parts == [1] {
            let is_odd = exponent.parts[0] & 1 == 1;
            return Some(Self::new(self.is_negative && is_odd, self.parts.clone()));
        }
        if exponent.parts.len() > 1 {
            return None;
        }
        let mut left = exponent.parts[0];
        if (self.bit_length() - 1).saturating_mul(left as usize) / 32 > most {
            return None;
        }
        let (mut result, mut base) = (Self::from_i64(1), self.clone());
        loop {
            if left & 1 == 1 {
                result = result.times(&base);
            }
            left >>= 1;
            if left == 0 {
                return Some(result);
            }
            base = base.times(&base);
        }
    }

    fn shift_left(&self, count: usize) -> Self {
        let mut parts = vec![0; count / 32];
        parts.extend(shift_up(
            &self.parts,
            u32::try_from(count % 32).unwrap_or(0),
        ));
        Self::new(self.is_negative, parts)
    }

    fn shift_right_plain(&self, count: usize) -> Self {
        let skipped = self.parts.get(count / 32..).unwrap_or_default();
        let bits = count % 32;
        let mut parts = Vec::with_capacity(skipped.len());
        for (place, part) in skipped.iter().enumerate() {
            let high = skipped.get(place + 1).copied().unwrap_or(0);
            let both = u64::from(high) << 32 | u64::from(*part);
            parts.push(halves(both >> bits).0);
        }
        Self::new(self.is_negative, parts)
    }

    #[must_use]
    pub fn shifted(&self, by: &Self, is_right: bool, most: usize) -> Option<Self> {
        let goes_right = is_right != by.is_negative;
        if self.is_zero() {
            return Some(self.clone());
        }
        let count = match by.parts[..] {
            [] => 0,
            [count] => count as usize,
            _ if goes_right => usize::MAX,
            _ => return None,
        };
        if goes_right {
            let short = self.shift_right_plain(count.min(self.parts.len() * 32 + 32));
            if self.is_negative {
                let is_exact =
                    count < self.parts.len() * 32 && short.shift_left(count).parts == self.parts;
                if !is_exact {
                    return Some(short.minus(&Self::from_i64(1)));
                }
            }
            return Some(short);
        }
        (self.parts.len() + count / 32 <= most).then(|| self.shift_left(count))
    }

    fn twos(&self, size: usize) -> Vec<u32> {
        let mut parts = self.parts.clone();
        parts.resize(size, 0);
        if self.is_negative {
            let mut carry = true;
            for part in &mut parts {
                (*part, carry) = (!*part).overflowing_add(carry.into());
            }
        }
        parts
    }

    fn from_twos(mut parts: Vec<u32>) -> Self {
        let is_negative = parts.last().is_some_and(|last| last >> 31 == 1);
        if is_negative {
            let mut carry = true;
            for part in &mut parts {
                (*part, carry) = (!*part).overflowing_add(carry.into());
            }
        }
        Self::new(is_negative, parts)
    }

    #[must_use]
    pub fn bits(&self, other: &Self, work: fn(u32, u32) -> u32) -> Self {
        let size = self.parts.len().max(other.parts.len()) + 1;
        let pairs = self.twos(size).into_iter().zip(other.twos(size));
        Self::from_twos(pairs.map(|(one, two)| work(one, two)).collect())
    }

    #[must_use]
    pub fn in_bits(&self, bits: usize, is_signed: bool) -> Self {
        if bits == 0 {
            return Self::default();
        }
        let size = bits.div_ceil(32);
        if size > self.parts.len() + 1 && (is_signed || !self.is_negative) {
            return self.clone();
        }
        let mut parts = self.twos(size + 1);
        parts.truncate(size);
        let spare = (size * 32 - bits) % 32;
        let last = &mut parts[size - 1];
        *last = *last << spare >> spare;
        let is_negative = is_signed && *last >> (31 - spare) & 1 == 1;
        if is_negative {
            if spare > 0 {
                *last |= u32::MAX << (32 - spare);
            }
            return Self::from_twos(parts);
        }
        Self::new(false, parts)
    }

    #[must_use]
    pub fn order(&self, other: &Self) -> Ordering {
        match (self.is_negative, other.is_negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => order(&self.parts, &other.parts),
            (true, true) => order(&other.parts, &self.parts),
        }
    }

    #[must_use]
    pub fn order_with(&self, number: f64) -> Option<Ordering> {
        if number.is_nan() {
            return None;
        }
        if number.is_infinite() {
            return Some(if number > 0.0 {
                Ordering::Less
            } else {
                Ordering::Greater
            });
        }
        let whole = math::floor(number);
        let order = self.order(&Self::from_f64(whole + 0.0)?);
        if order == Ordering::Equal && whole < number {
            return Some(Ordering::Less);
        }
        Some(order)
    }
}
