//! Behaviour of `encode_real`. The oracle is a bit-exact read-back through
//! `str::parse::<f64>()`, plus exact text where the rules fix it.

use step::{Header, Part21Writer, StepError, Value, encode_real};

fn enc(x: f64) -> String {
    encode_real(x).unwrap()
}

/// Encodes `x` and asserts that parsing the token gives back the same bits.
fn assert_round_trip(x: f64) -> String {
    let t = enc(x);
    let back: f64 = t
        .parse()
        .unwrap_or_else(|e| panic!("{t:?} does not parse: {e}"));
    assert_eq!(back.to_bits(), x.to_bits(), "{x:e} encoded as {t:?}");
    t
}

/// `[sign] digit+ "." digit* ["E" [sign] digit+]`, checked by hand.
fn matches_grammar(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return false;
    }
    if i >= b.len() || b[i] != b'.' {
        return false;
    }
    i += 1;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == b.len() {
        return true;
    }
    if b[i] != b'E' {
        return false;
    }
    i += 1;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    i > start && i == b.len()
}

/// A small seeded xorshift64* generator, so the random cases are repeatable.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

#[test]
fn zero() {
    assert_eq!(enc(0.0), "0.0");
    assert_round_trip(0.0);
}

#[test]
fn negative_zero_keeps_its_sign() {
    let t = enc(-0.0);
    assert_eq!(t, "-0.0");
    let back: f64 = t.parse().unwrap();
    assert!(back.is_sign_negative());
    assert_eq!(back.to_bits(), (-0.0f64).to_bits());
}

#[test]
fn one_and_minus_one() {
    assert_eq!(enc(1.0), "1.0");
    assert_eq!(enc(-1.0), "-1.0");
    assert_eq!(enc(1.5), "1.5");
    assert_eq!(enc(-2.0), "-2.0");
    assert_eq!(enc(100.0), "100.0");
}

#[test]
fn tiny_values_use_an_exponent() {
    assert_eq!(enc(1e-300), "1.E-300");
    assert_round_trip(1e-300);
    assert_eq!(enc(1e-5), "1.E-5");
    assert_round_trip(1e-5);
    assert_eq!(enc(1.5e-7), "1.5E-7");
    assert_round_trip(1.5e-7);
}

#[test]
fn smallest_subnormal() {
    let x = f64::from_bits(1);
    assert_eq!(enc(x), "5.E-324");
    let back: f64 = enc(x).parse().unwrap();
    assert_eq!(back.to_bits(), 1);
}

#[test]
fn largest_subnormal_and_min_positive_read_back() {
    let largest_subnormal = f64::from_bits(0x000F_FFFF_FFFF_FFFF);
    let t = assert_round_trip(largest_subnormal);
    assert!(matches_grammar(&t), "{t:?}");
    let t = assert_round_trip(f64::MIN_POSITIVE);
    assert!(matches_grammar(&t), "{t:?}");
    assert_eq!(t, "2.2250738585072014E-308");
}

#[test]
fn max_and_min() {
    assert_eq!(enc(f64::MAX), "1.7976931348623157E308");
    assert_eq!(enc(f64::MIN), "-1.7976931348623157E308");
    assert_round_trip(f64::MAX);
    assert_round_trip(f64::MIN);
}

#[test]
fn seventeen_digit_values_read_back_bit_exact() {
    let values = [
        0.1 + 0.2,
        1.0 + f64::EPSILON,
        std::f64::consts::PI,
        1.0 / 3.0,
        f64::EPSILON,
        9007199254740993.0,
    ];
    for x in values {
        let t = assert_round_trip(x);
        assert!(matches_grammar(&t), "{t:?}");
        let t = assert_round_trip(-x);
        assert!(matches_grammar(&t), "{t:?}");
    }
}

#[test]
fn seventeen_digit_values_have_the_expected_text() {
    assert_eq!(enc(0.1 + 0.2), "0.30000000000000004");
    assert_eq!(enc(1.0 + f64::EPSILON), "1.0000000000000002");
    assert_eq!(enc(std::f64::consts::PI), "3.141592653589793");
    assert_eq!(enc(1.0 / 3.0), "0.3333333333333333");
    assert_eq!(enc(f64::EPSILON), "2.220446049250313E-16");
    // The literal 9007199254740993.0 rounds to 2^53.
    assert_eq!(enc(9007199254740993.0), "9007199254740992.0");
    assert_eq!(enc(-std::f64::consts::PI), "-3.141592653589793");
}

#[test]
fn high_boundary_is_exclusive() {
    // |x| < 1e16 is plain; 1e16 itself uses an exponent.
    assert_eq!(enc(9999999999999998.0), "9999999999999998.0");
    assert_eq!(enc(1e16), "1.E16");
    assert_eq!(enc(1e15), "1000000000000000.0");
    assert_eq!(enc(-1e16), "-1.E16");
    assert_eq!(enc(-9999999999999998.0), "-9999999999999998.0");
    assert_round_trip(9999999999999998.0);
    assert_round_trip(1e16);
    assert_round_trip(1e15);
}

#[test]
fn just_over_the_high_boundary_uses_an_exponent() {
    let over = f64::from_bits(1e16f64.to_bits() + 1);
    let t = assert_round_trip(over);
    assert_eq!(t, "1.0000000000000002E16");
    assert_eq!(enc(1.2345678901234568e17), "1.2345678901234568E17");
}

#[test]
fn low_boundary_is_inclusive() {
    // 1e-4 <= |x| is plain.
    assert_eq!(enc(1e-4), "0.0001");
    assert_eq!(enc(-1e-4), "-0.0001");
    assert_round_trip(1e-4);
    assert_eq!(enc(1.5e-4), "0.00015");
    assert_eq!(enc(0.1), "0.1");
}

#[test]
fn next_double_below_the_low_boundary_uses_an_exponent() {
    let under = f64::from_bits(1e-4f64.to_bits() - 1);
    assert!(under < 1e-4);
    let t = assert_round_trip(under);
    assert!(t.contains("E-5"), "{t:?}");
    assert!(matches_grammar(&t), "{t:?}");
}

#[test]
fn next_double_above_the_low_boundary_is_plain() {
    let over = f64::from_bits(1e-4f64.to_bits() + 1);
    let t = assert_round_trip(over);
    assert!(!t.contains('E'), "{t:?}");
    assert!(t.starts_with("0.0001"), "{t:?}");
}

#[test]
fn exponent_form_has_no_plus_and_an_uppercase_e() {
    for x in [1e100, 1.5e200, 1e16, 1e-5, 1e-100] {
        let t = enc(x);
        assert!(t.contains('E'), "{t:?}");
        assert!(!t.contains('e'), "{t:?}");
        assert!(!t.contains('+'), "{t:?}");
        assert!(matches_grammar(&t), "{t:?}");
    }
    assert_eq!(enc(1e100), "1.E100");
}

#[test]
fn random_bit_patterns_match_the_grammar_and_read_back() {
    let mut rng = Rng(0x0123_4567_89AB_CDEF);
    let mut checked = 0;
    while checked < 200 {
        let x = f64::from_bits(rng.next());
        if !x.is_finite() {
            continue;
        }
        let t = assert_round_trip(x);
        assert!(matches_grammar(&t), "{x:e} encoded as {t:?}");
        checked += 1;
    }
}

#[test]
fn random_values_near_the_plain_range_match_the_grammar_and_read_back() {
    let mut rng = Rng(0xDEAD_BEEF_CAFE_F00D);
    for _ in 0..200 {
        let unit = (rng.next() >> 11) as f64 / (1u64 << 53) as f64;
        let exp = (rng.next() % 30) as i32 - 10; // 10^-10 .. 10^19
        let mut x = unit * 10f64.powi(exp);
        if rng.next() & 1 == 1 {
            x = -x;
        }
        let t = assert_round_trip(x);
        assert!(matches_grammar(&t), "{x:e} encoded as {t:?}");
    }
}

#[test]
fn nan_is_an_error() {
    assert!(matches!(
        encode_real(f64::NAN),
        Err(StepError::NonFiniteReal { value }) if value.is_nan()
    ));
}

#[test]
fn infinities_are_errors() {
    assert!(matches!(
        encode_real(f64::INFINITY),
        Err(StepError::NonFiniteReal { value }) if value == f64::INFINITY
    ));
    assert!(matches!(
        encode_real(f64::NEG_INFINITY),
        Err(StepError::NonFiniteReal { value }) if value == f64::NEG_INFINITY
    ));
}

#[test]
fn nan_in_add_does_not_consume_an_id() {
    let mut w = Part21Writer::new(Header::ap242("d", "f.stp", "2026-01-02T03:04:05")).unwrap();
    assert_eq!(w.next_id().get(), 1);
    let r = w.add("X", &[Value::Integer(1), Value::Real(f64::NAN)]);
    assert!(matches!(r, Err(StepError::NonFiniteReal { .. })));
    assert_eq!(w.next_id().get(), 1);
    let id = w.add("Y", &[Value::Real(2.5)]).unwrap();
    assert_eq!(id.get(), 1);
    let out = w.finish();
    assert!(out.contains("\nDATA;\n#1=Y(2.5);\nENDSEC;\n"), "{out}");
    assert!(!out.contains("X("), "{out}");
}
