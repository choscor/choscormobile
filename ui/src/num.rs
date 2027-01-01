use core::f32::consts::PI;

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

fn sine_near_zero(radians: f32) -> f32 {
    let square = radians * radians;
    radians
        * (1.0
            - square / 6.0
                * (1.0
                    - square / 20.0
                        * (1.0 - square / 42.0 * (1.0 - square / 72.0 * (1.0 - square / 110.0)))))
}

pub fn sine(degrees: f32) -> f32 {
    let turns = to_f32(round(degrees / 360.0));
    let degrees = degrees - turns * 360.0;
    let degrees = if degrees > 90.0 {
        180.0 - degrees
    } else if degrees < -90.0 {
        -180.0 - degrees
    } else {
        degrees
    };
    sine_near_zero(degrees * (PI / 180.0))
}

pub fn cosine(degrees: f32) -> f32 {
    sine(90.0 - degrees)
}

pub fn angle(x: f32, y: f32) -> f32 {
    let (across, down) = (x.abs(), y.abs());
    let most = across.max(down);
    if most <= 0.0 {
        return 0.0;
    }
    let share = across.min(down) / most;
    let square = share * share;
    let steep = share
        * (0.999_215 + square * (-0.321_175_3 + square * (0.146_264_46 - square * 0.038_986_5)));
    let first = steep * (180.0 / PI);
    let first = if down > across { 90.0 - first } else { first };
    let half = if x < 0.0 { 180.0 - first } else { first };
    if y < 0.0 { 360.0 - half } else { half }
}

#[cfg(test)]
mod tests {
    use super::{angle, ceil, cosine, floor, round, sine, square_root};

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
    fn turns_are_close() {
        for step in -40..=40_i16 {
            let degrees = f32::from(step) * 17.5;
            let (found, expected) = (sine(degrees), degrees.to_radians().sin());
            assert!(
                (found - expected).abs() < 1e-4,
                "{degrees}: {found} {expected}"
            );
            let back = angle(cosine(degrees), sine(degrees));
            let apart = (back - degrees).rem_euclid(360.0);
            assert!(apart.min(360.0 - apart) < 0.1, "{degrees}: {back}");
        }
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
