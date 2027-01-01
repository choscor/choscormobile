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
