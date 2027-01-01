#[expect(clippy::cast_possible_truncation)]
pub fn floor(value: f32) -> i32 {
    let whole = value as i32;
    if to_f32(whole) > value {
        whole.saturating_sub(1)
    } else {
        whole
    }
}

pub fn ceil(value: f32) -> i32 {
    floor(-value).saturating_neg()
}

pub fn round(value: f32) -> i32 {
    floor(value + 0.5)
}

#[expect(clippy::cast_precision_loss)]
pub const fn to_f32(value: i32) -> f32 {
    value as f32
}

pub fn count_to_f32(count: usize) -> f32 {
    to_f32(i32::try_from(count).unwrap_or(i32::MAX))
}

pub fn index(value: i32) -> usize {
    usize::try_from(value).unwrap_or(0)
}

pub fn coverage(amount: f32) -> u8 {
    u8::try_from(round(amount.abs().min(1.0) * 255.0)).unwrap_or(u8::MAX)
}

pub fn square_root(value: f32) -> f32 {
    if value <= 0.0 {
        return 0.0;
    }
    let guess = f32::from_bits((value.to_bits() >> 1) + 0x1FC0_0000);
    (0..3).fold(guess, |guess, _| f32::midpoint(guess, value / guess))
}

#[cfg(test)]
mod tests {
    use super::{ceil, floor, round, square_root};

    #[test]
    fn rounds_both_ways() {
        assert_eq!(
            [floor(-1.5), floor(1.5), ceil(-1.5), ceil(1.5)],
            [-2, 1, -1, 2]
        );
        assert_eq!(
            [round(-0.5), round(0.5), round(1.4), floor(f32::NAN)],
            [0, 1, 1, 0]
        );
        assert_eq!(
            [floor(f32::INFINITY), floor(f32::NEG_INFINITY)],
            [i32::MAX, i32::MIN]
        );
    }

    #[test]
    fn square_roots_are_close() {
        for value in [1e-6_f32, 0.25, 2.0, 144.0, 1e9] {
            assert!(
                (square_root(value) / value.sqrt() - 1.0).abs() < 1e-6,
                "{value}"
            );
        }
        assert!(square_root(0.0).abs() < f32::EPSILON);
    }
}
