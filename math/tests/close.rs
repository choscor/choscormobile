use choscormobile_math as math;

fn apart(found: f64, wanted: f64) -> f64 {
    if found.to_bits() == wanted.to_bits() || found.is_nan() && wanted.is_nan() {
        return 0.0;
    }
    (found - wanted).abs() / f64::max(wanted.abs() * f64::EPSILON, f64::MIN_POSITIVE)
}

fn samples() -> Vec<f64> {
    let mut state = 11_u64;
    let mut values: Vec<f64> = (0..200_000)
        .map(|index| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let share = f64::from(u32::try_from(state >> 32).unwrap()) / 4_294_967_296.0;
            let size = [1.0, 10.0, 700.0, 1e-3, 1e4][index % 5];
            (share - 0.5) * 2.0 * size
        })
        .collect();
    values.extend([0.0, -0.0, 0.5, -0.5, 1.5, 2.5, -2.5, 1.0, -1.0]);
    values.extend([f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 5e-324, 1e300]);
    values
}

fn compare(name: &str, most: f64, ours: fn(f64) -> f64, known: fn(f64) -> f64) {
    let worst = samples()
        .into_iter()
        .map(|value| (apart(ours(value), known(value)), value))
        .max_by(|one, two| one.0.total_cmp(&two.0))
        .unwrap();
    assert!(
        worst.0 <= most,
        "{name}({}) is {} steps off: {} and not {}",
        worst.1,
        worst.0,
        ours(worst.1),
        known(worst.1)
    );
}

#[test]
fn whole_numbers_are_exact() {
    compare("floor", 0.0, math::floor, f64::floor);
    compare("ceil", 0.0, math::ceil, f64::ceil);
    compare("truncate", 0.0, math::truncate, f64::trunc);
    compare("round_even", 0.0, math::round_even, f64::round_ties_even);
    compare("square_root", 0.0, math::square_root, f64::sqrt);
}

#[test]
fn powers_are_close() {
    compare("cube_root", 2.0, math::cube_root, f64::cbrt);
    compare("exp", 2.0, math::exp, f64::exp);
    compare("exp_less_one", 4.0, math::exp_less_one, f64::exp_m1);
    compare("ln", 2.0, math::ln, f64::ln);
    compare("ln_one_more", 4.0, math::ln_one_more, f64::ln_1p);
    for (base, exponent) in samples().into_iter().zip(samples().into_iter().skip(7)) {
        let (found, wanted) = (math::power(base, exponent), base.powf(exponent));
        assert!(
            apart(found, wanted) <= f64::max(4.0, exponent.abs() / 50.0),
            "{base} ^ {exponent}: {found} and not {wanted}"
        );
    }
}

#[test]
fn turns_are_close() {
    for value in samples() {
        for (name, found, wanted) in [
            ("sine", math::sine(value), value.sin()),
            ("cosine", math::cosine(value), value.cos()),
            ("arc_tangent", math::arc_tangent(value), value.atan()),
            ("arc_sine", math::arc_sine(value), value.asin()),
            ("arc_cosine", math::arc_cosine(value), value.acos()),
        ] {
            let near = value.abs() > 1e5 || (found - wanted).abs() < 1e-15;
            assert!(
                near || apart(found, wanted) <= 4.0,
                "{name}({value}): {found} and not {wanted}"
            );
        }
    }
}
