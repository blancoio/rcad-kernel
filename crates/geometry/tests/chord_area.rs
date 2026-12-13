//! S8a-2: `Circle2::chord_area` and `Ellipse2::chord_area`, the signed area
//! between an arc and its chord, in the direction of increasing parameter.
//! Short arcs and the ends of the range are in `chord_area_boundaries.rs`.
//! NOT COMPILED until the API exists.
//!
//! Closed form (spec 2.2), with `k = start x quarter` (the 2-D cross product)
//! and `dt` the length of the domain: `k/2 * (dt - sin dt)`.
//! Oracles: `oracle/chord_area.py` and `oracle/loop_areas.py`. Each value
//! there is the closed form at the EXACT f64 `dt` the test builds (so the
//! oracle sees what the code sees), with `sin` from an 80-digit series, never
//! from libm. The r = 1/8 table below was derived with
//! `chord_area(Fraction(1, 64), dt)` from `oracle/chord_area.py`.
//!
//! The sign convention: the path is the arc, then the straight side back to
//! its start. An arc that turns anticlockwise has a positive area.

use geometry::{Circle2, Ellipse2, ParameterRange, Point2, SignedArea, Vector2, Winding};
use numeric::Tolerance;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, PI, TAU};

const EPS: f64 = f64::EPSILON;

fn p(u: f64, v: f64) -> Point2 {
    Point2::new(u, v)
}

fn v(u: f64, w: f64) -> Vector2 {
    Vector2::new(u, w)
}

fn range(start: f64, end: f64) -> ParameterRange {
    ParameterRange::new(start, end).unwrap()
}

fn circle(centre: Point2, start: Vector2, winding: Winding, start_t: f64, end_t: f64) -> Circle2 {
    Circle2::new(centre, start, winding, range(start_t, end_t)).unwrap()
}

fn ellipse(centre: Point2, start: Vector2, quarter: Vector2, start_t: f64, end_t: f64) -> Ellipse2 {
    Ellipse2::new(
        centre,
        start,
        quarter,
        range(start_t, end_t),
        Tolerance::default(),
    )
    .unwrap()
}

/// 2^e as an f64, for e in -1022..=1023.
fn pow2(e: i32) -> f64 {
    assert!((-1022..=1023).contains(&e));
    f64::from_bits(((e + 1023) as u64) << 52)
}

/// The value is within the bound of the oracle, allowing half an ulp of the
/// oracle because the oracle was rounded once to f64.
fn assert_sound(got: SignedArea, oracle: f64, what: &str) {
    let slack = EPS * oracle.abs() / 2.0;
    assert!(
        (got.value() - oracle).abs() <= got.bound() + slack,
        "{what}: value {:e} bound {:e} oracle {oracle:e}",
        got.value(),
        got.bound()
    );
    assert!(
        got.bound().is_finite() && got.bound() >= 0.0,
        "{what}: bound {:e}",
        got.bound()
    );
}

// --- closed forms (oracle/chord_area.py) -------------------------------------

/// (k, dt, oracle): unit circle, radius 3 and radius 5 (start (3,4)); each
/// away from cancellation, so the value is also accurate to a few ulps.
fn circle_rows() -> Vec<(&'static str, Vector2, f64, f64)> {
    vec![
        // oracle UNIT_HALF: the half disc, pi/2 to the dt's rounding
        ("unit half", v(1.0, 0.0), PI, 1.5707963267948966),
        ("unit quarter", v(1.0, 0.0), FRAC_PI_2, 0.2853981633974483),
        ("unit full turn", v(1.0, 0.0), TAU, 3.141592653589793),
        // k = 9
        ("r3 half", v(3.0, 0.0), PI, 14.137166941154069),
        // start (3, 4): k = 25, with a start that is not on an axis
        ("r5 third", v(3.0, 4.0), FRAC_PI_3, 2.264651842651988),
    ]
}

/// Each row against `k/2 (dt - sin dt)` (oracle CIRCLE rows): sound, and also
/// within 8 ulps, since none of these rows cancels (dt >= pi/3, so
/// `dt - sin dt > 0.17 dt`) and the formula is a handful of roundings.
/// The 8 ulps is a sanity target, not the bound: the bound is what is checked
/// for soundness; this catches a formula that is sound only because its bound
/// is huge.
#[test]
fn circle_chord_area_matches_the_closed_form() {
    for (name, start, dt, oracle) in circle_rows() {
        let got = circle(p(0.0, 0.0), start, Winding::CounterClockwise, 0.0, dt).chord_area();
        assert_sound(got, oracle, name);
        assert!(
            (got.value() - oracle).abs() <= 8.0 * EPS * oracle,
            "{name}: value {:e} is more than 8 ulp from {oracle:e}",
            got.value()
        );
    }
}

#[test]
fn ellipse_chord_area_matches_the_closed_form() {
    // start (3, 0), quarter (1, 2): not perpendicular, k = 3*2 - 0*1 = 6.
    let (s, q) = (v(3.0, 0.0), v(1.0, 2.0));
    let rows = [
        ("half", PI, 9.42477796076938),          // oracle ELLIPSE_HALF
        ("one radian", 1.0, 0.4755870455763105), // ELLIPSE_ONE
        ("full turn", TAU, 18.84955592153876),   // ELLIPSE_FULL
    ];
    for (name, dt, oracle) in rows {
        let got = ellipse(p(0.0, 0.0), s, q, 0.0, dt).chord_area();
        assert_sound(got, oracle, name);
        assert!((got.value() - oracle).abs() <= 8.0 * EPS * oracle, "{name}");
    }
}

/// Soundness over a grid of radii and angles (oracle SWEEP rows): radius,
/// dt, value. Values from 1e-12 to 50, with cancellation at the small dt.
const SWEEP: [(f64, f64, f64); 30] = [
    (1.5, 0.001, 1.8749999062500023e-10),
    (1.5, 0.1, 0.00018740627231832868),
    (1.5, 0.5, 0.023146269070271626),
    (1.5, 1.0, 0.17834514209111643),
    (1.5, 2.0, 1.2270403948211082),
    (1.5, 3.0, 3.2162399909326496),
    (1.5, 4.0, 5.35140280722142),
    (1.5, 5.0, 6.703789808996031),
    (1.5, 6.0, 7.064342435473792),
    (1.5, 6.283185307179586, 7.0685834705770345),
    (4.0, 0.001, 1.3333332666666684e-09),
    (4.0, 0.1, 0.0013326668253747817),
    (4.0, 0.5, 0.16459569116637598),
    (4.0, 1.0, 1.268232121536828),
    (4.0, 2.0, 8.725620585394546),
    (4.0, 3.0, 22.87103993552106),
    (4.0, 4.0, 38.05441996246343),
    (4.0, 5.0, 47.671394197305105),
    (4.0, 6.0, 50.23532398559141),
    (4.0, 6.283185307179586, 50.26548245743669),
    (0.125, 0.001, 1.3020832682291683e-12),
    (0.125, 0.1, 1.3014324466550602e-06),
    (0.125, 0.5, 0.00016073797965466405),
    (0.125, 1.0, 0.0012385079311883086),
    (0.125, 2.0, 0.008521113852924362),
    (0.125, 3.0, 0.022334999937032286),
    (0.125, 4.0, 0.03716251949459319),
    (0.125, 5.0, 0.04655409589580577),
    (0.125, 6.0, 0.04905793357967911),
    (0.125, 6.283185307179586, 0.04908738521234052),
];

/// Soundness only (no ulp target): at dt = 0.001 the subtraction `dt - sin dt`
/// cancels about 22 bits, so the relative error is large and only the bound
/// can be checked. Radii 1/8, 3/2 and 4 cover a dyadic, a non-dyadic and a
/// large k; the dt run from cancellation to a full turn.
#[test]
fn the_bound_holds_across_radii_and_angles() {
    for (r, dt, oracle) in SWEEP {
        let got = circle(p(0.0, 0.0), v(r, 0.0), Winding::CounterClockwise, 0.0, dt).chord_area();
        assert_sound(got, oracle, &format!("r {r} dt {dt}"));
    }
}

// --- what the area may not depend on ----------------------------------------

/// The domain's start does not matter, only its length: end - start is exact
/// for these dyadic ends, and the result is the same bit for bit.
#[test]
fn the_start_of_the_domain_does_not_matter() {
    let starts = [-3.0, 0.0, 0.5, 1.0, 100.25, 8000.0];
    let reference = circle(
        p(0.0, 0.0),
        v(3.0, 4.0),
        Winding::CounterClockwise,
        0.0,
        0.75,
    )
    .chord_area();
    let ellipse_ref = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), 0.0, 0.75).chord_area();
    for s in starts {
        let c = circle(
            p(0.0, 0.0),
            v(3.0, 4.0),
            Winding::CounterClockwise,
            s,
            s + 0.75,
        )
        .chord_area();
        assert_eq!(c, reference, "circle, start {s}");
        let e = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), s, s + 0.75).chord_area();
        assert_eq!(e, ellipse_ref, "ellipse, start {s}");
    }
}

/// The centre does not enter the formula, so a far-off arc is as good as one
/// at the origin, bit for bit (spec 2.2). The first centre, `(2^40, -2^40)`,
/// is spec 5.3's translation case: the chord area is unchanged bit for bit
/// there, value and bound, for the circle and the ellipse alike; the
/// topology-level `a_far_offset_keeps_the_winding` then only has to check the
/// winding.
#[test]
fn the_centre_does_not_matter_even_at_a_far_offset() {
    let far = pow2(40);
    let at = |c: Point2| {
        (
            circle(c, v(3.0, 4.0), Winding::CounterClockwise, 0.0, 2.0).chord_area(),
            ellipse(c, v(3.0, 0.0), v(1.0, 2.0), 0.0, 2.0).chord_area(),
        )
    };
    let home = at(p(0.0, 0.0));
    for c in [p(far, -far), p(-1e10, 3.0), p(1e300, 1e300), p(0.1, 0.2)] {
        assert_eq!(at(c), home, "centre {c:?}");
    }
}

// --- direction and symmetry --------------------------------------------------

/// A clockwise circle has `quarter` negated, so `k = start x quarter` is
/// negated exactly and nothing else in the formula changes: the value is the
/// exact negation (compared bit for bit), and the bound, built from `|k|`
/// terms, is the same.
#[test]
fn a_clockwise_circle_has_the_negated_area() {
    for start in [v(1.0, 0.0), v(3.0, 4.0), v(3.0, 0.0), v(0.0, 2.0)] {
        for dt in [0.5, PI, TAU] {
            let ccw = circle(p(0.0, 0.0), start, Winding::CounterClockwise, 0.0, dt).chord_area();
            let cw = circle(p(0.0, 0.0), start, Winding::Clockwise, 0.0, dt).chord_area();
            assert_eq!(cw.value(), -ccw.value(), "{start:?} {dt}");
            assert_eq!(cw.bound(), ccw.bound(), "{start:?} {dt}");
        }
    }
}

#[test]
fn an_ellipse_turning_the_other_way_has_the_negated_area() {
    // Quarter (1, -2): k = 3*(-2) - 0*1 = -6.
    let ccw = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), 0.0, PI).chord_area();
    let cw = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, -2.0), 0.0, PI).chord_area();
    assert_eq!(cw.value(), -ccw.value());
    assert_eq!(cw.bound(), ccw.bound());
    assert_eq!(cw.winding().is_none(), ccw.winding().is_none());
}

/// An ellipse with perpendicular, equal vectors is a circle: the two types
/// agree within their bounds.
#[test]
fn an_ellipse_that_is_a_circle_agrees_with_circle2() {
    for dt in [0.5, 2.0, PI, 5.0] {
        let c = circle(
            p(1.0, -2.0),
            v(2.0, 0.0),
            Winding::CounterClockwise,
            0.0,
            dt,
        )
        .chord_area();
        let e = ellipse(p(1.0, -2.0), v(2.0, 0.0), v(0.0, 2.0), 0.0, dt).chord_area();
        assert!(
            (c.value() - e.value()).abs() <= c.bound() + e.bound(),
            "dt {dt}: {c:?} {e:?}"
        );
    }
}

// --- dynamic range -----------------------------------------------------------

/// Scaling the radius by 2^k scales k = start x quarter by 4^k exactly, so the
/// value scales by 4^k bit for bit (no underflow or overflow in this range).
#[test]
fn scaling_the_radius_scales_the_area_by_its_square() {
    let unit = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::CounterClockwise, 0.0, PI).chord_area();
    for k in (-400..=400).step_by(50) {
        let got = circle(
            p(0.0, 0.0),
            v(pow2(k), 0.0),
            Winding::CounterClockwise,
            0.0,
            PI,
        )
        .chord_area();
        assert_eq!(
            got.value().to_bits(),
            (unit.value() * pow2(2 * k)).to_bits(),
            "k = {k}"
        );
        assert!(got.bound().is_finite() && got.bound() >= 0.0, "k = {k}");
        assert_eq!(got.winding(), Some(Winding::CounterClockwise), "k = {k}");
    }
}

/// Tightness (spec 3): a unit half circle's bound is about 1e-15 by the
/// derivation; 1e-13 only stops it being absurdly loose.
#[test]
fn the_bound_on_a_unit_half_circle_is_small() {
    let got = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::CounterClockwise, 0.0, PI).chord_area();
    assert!(got.bound() > 0.0 && got.bound() < 1e-13, "{got:?}");
}

// --- with the polygon: whole loops, geometry only (oracle HALF_DISC_TRUE ...) -

/// A half disc: the diameter's polygon has no area, so the loop's area is the
/// chord area. True area pi/2; the f64 dt differs from pi by ~1e-16 and the
/// slack allows it.
#[test]
fn a_half_disc_is_pi_over_two_either_way() {
    let corners = [p(1.0, 0.0), p(-1.0, 0.0)];
    let up = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::CounterClockwise, 0.0, PI);
    let area = SignedArea::polygon(&corners).plus(up.chord_area());
    assert!((area.value() - 1.5707963267948966).abs() <= area.bound() + 4.0 * EPS);
    assert_eq!(area.winding(), Some(Winding::CounterClockwise));
    let down = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::Clockwise, 0.0, PI);
    let area = SignedArea::polygon(&corners).plus(down.chord_area());
    assert!((area.value() + 1.5707963267948966).abs() <= area.bound() + 4.0 * EPS);
    assert_eq!(area.winding(), Some(Winding::Clockwise));
}

/// A quarter disc: line, arc, line. Corners: (0,0) (1,0) | (1,0) (0,1) |
/// (0,1) (0,0). Polygon 1/2 plus the arc's chord area (pi/2 - 1)/2 is pi/4.
#[test]
fn a_quarter_disc_is_pi_over_four() {
    let corners = [
        p(0., 0.),
        p(1., 0.),
        p(1., 0.),
        p(0., 1.),
        p(0., 1.),
        p(0., 0.),
    ];
    let arc = circle(
        p(0.0, 0.0),
        v(1.0, 0.0),
        Winding::CounterClockwise,
        0.0,
        FRAC_PI_2,
    );
    let area = SignedArea::polygon(&corners).plus(arc.chord_area());
    assert!(
        (area.value() - 0.7853981633974483).abs() <= area.bound() + 4.0 * EPS,
        "{area:?}"
    );
    assert_eq!(area.winding(), Some(Winding::CounterClockwise));
}

/// The half ellipse and its diameter: pi * |k| / 2 = 3 pi (oracle
/// ELLIPSE_HALF_TRUE).
#[test]
fn half_an_ellipse_and_its_diameter_is_three_pi() {
    let corners = [p(3.0, 0.0), p(-3.0, 0.0)];
    let arc = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), 0.0, PI);
    let area = SignedArea::polygon(&corners).plus(arc.chord_area());
    assert!(
        (area.value() - 9.42477796076938).abs() <= area.bound() + 16.0 * EPS,
        "{area:?}"
    );
    assert_eq!(area.winding(), Some(Winding::CounterClockwise));
}

// --- r = 1/8, dt from 2^-30 to 2 pi (oracle chord_area(1/64, dt)) --------------

/// (name, dt, k/2 (dt - sin dt) with k = 1/64): derived with
/// `chord_area(Fraction(1, 64), dt)` at the exact f64 `dt`.
const EIGHTH: [(&str, f64, f64); 10] = [
    ("2^-30", 9.313225746154785e-10, 1.0518145402946823e-30),
    ("2^-20", 9.5367431640625e-07, 1.1293772630056824e-21),
    ("2^-10", 9.765625e-04, 1.2126595445397898e-12),
    ("2^-5", 3.125e-02, 3.973448964000985e-08),
    ("1/2", 0.5, 0.00016073797965466405),
    ("1", 1.0, 0.0012385079311883086),
    ("pi/2", FRAC_PI_2, 0.004459346303085129),
    ("3", 3.0, 0.022334999937032286),
    ("pi", PI, 0.02454369260617026),
    ("2 pi", TAU, 0.04908738521234052),
];

/// Every dt from 2^-30 to 2 pi on a circle of radius 1/8 is sound (the value
/// is within the bound of the oracle, allowing the oracle's own rounding of
/// half an ulp), whatever the cancellation in `dt - sin dt`.
#[test]
fn an_eighth_radius_circle_is_sound_from_a_tiny_arc_to_a_full_turn() {
    for (name, dt, oracle) in EIGHTH {
        let got = circle(
            p(0.0, 0.0),
            v(0.125, 0.0),
            Winding::CounterClockwise,
            0.0,
            dt,
        )
        .chord_area();
        assert_sound(got, oracle, name);
    }
}

/// From dt = pi/2 up the subtraction `dt - sin dt` does not cancel (it is at
/// least 0.36 of dt), so the value itself is within 8 ulps of the oracle: this
/// stops a bound that is sound only because it is huge.
#[test]
fn an_eighth_radius_circle_is_accurate_where_nothing_cancels() {
    for (name, dt, oracle) in EIGHTH.iter().filter(|r| r.1 >= FRAC_PI_2) {
        let got = circle(
            p(0.0, 0.0),
            v(0.125, 0.0),
            Winding::CounterClockwise,
            0.0,
            *dt,
        )
        .chord_area();
        assert!(
            (got.value() - oracle).abs() <= 8.0 * EPS * oracle,
            "{name}: value {:e} oracle {oracle:e}",
            got.value()
        );
    }
}

/// The half disc and the quarter disc at r = 1/8: pi r^2 / 2 = pi/128 and
/// r^2 (pi/2 - 1) / 2 = (pi/2 - 1)/128, the table's pi and pi/2 rows
/// (derived by hand: k = 1/64, `dt - sin dt` is pi and pi/2 - 1).
#[test]
fn half_and_quarter_discs_have_their_closed_forms_at_radius_one_eighth() {
    let half = circle(
        p(0.0, 0.0),
        v(0.125, 0.0),
        Winding::CounterClockwise,
        0.0,
        PI,
    )
    .chord_area();
    let true_half = PI * 0.125 * 0.125 / 2.0;
    assert!((half.value() - true_half).abs() <= half.bound() + 4.0 * EPS * true_half);
    let quarter = circle(
        p(0.0, 0.0),
        v(0.125, 0.0),
        Winding::CounterClockwise,
        0.0,
        FRAC_PI_2,
    )
    .chord_area();
    let true_quarter = 0.125 * 0.125 * (PI / 2.0 - 1.0) / 2.0;
    assert!((quarter.value() - true_quarter).abs() <= quarter.bound() + 4.0 * EPS * true_quarter);
}

/// A full turn is `k pi` (here k = 1/64 and 6): the chord has no length, so
/// the area is the whole swept `k/2 * 2 pi`. The f64 dt is within 2.5e-16 of
/// 2 pi, which moves the area by less than the slack.
#[test]
fn a_full_turn_is_k_pi() {
    let c = circle(
        p(0.0, 0.0),
        v(0.125, 0.0),
        Winding::CounterClockwise,
        0.0,
        TAU,
    )
    .chord_area();
    let want = PI / 64.0;
    assert!(
        (c.value() - want).abs() <= c.bound() + 4.0 * EPS * want,
        "{c:?}"
    );
    let e = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), 0.0, TAU).chord_area();
    let want = 6.0 * PI;
    assert!(
        (e.value() - want).abs() <= e.bound() + 4.0 * EPS * want,
        "{e:?}"
    );
    assert_eq!(c.winding(), Some(Winding::CounterClockwise));
    assert_eq!(e.winding(), Some(Winding::CounterClockwise));
}

/// The ellipse's chord over half its domain is its diameter: no area is taken
/// off, so the area is pi |s x q| / 2, for three (s, q) pairs including ones
/// that are not perpendicular. |s x q| = 6, 5 and 2; the oracle is pi * |cross|
/// / 2 in 80 digits, rounded to f64 (3 pi, 5 pi / 2 and pi / 1).
#[test]
fn half_an_ellipse_is_pi_times_the_cross_product_over_two() {
    let rows = [
        (v(3.0, 0.0), v(1.0, 2.0), 9.42477796076938),
        (v(0.0, 2.0), v(-2.5, 0.0), 7.853981633974483),
        (v(1.0, 1.0), v(-0.5, 1.5), 3.141592653589793),
    ];
    for (i, (s, q, want)) in rows.iter().enumerate() {
        let got = ellipse(p(0.0, 0.0), *s, *q, 0.0, PI).chord_area();
        assert!(
            (got.value() - want).abs() <= got.bound() + 4.0 * EPS * want,
            "row {i}: {got:?}"
        );
        assert_eq!(got.winding(), Some(Winding::CounterClockwise), "row {i}");
    }
}

/// Moving the start of the domain by an angle that is not dyadic changes
/// `end - start` by rounding only, so the two areas agree within their
/// bounds.
#[test]
fn a_non_dyadic_shift_of_the_domain_agrees_within_the_bounds() {
    let reference = circle(
        p(0.0, 0.0),
        v(3.0, 4.0),
        Winding::CounterClockwise,
        0.0,
        0.75,
    )
    .chord_area();
    let ellipse_ref = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), 0.0, 0.75).chord_area();
    for s in [0.1, 0.3, 1.7, -2.9, 12.345] {
        let c = circle(
            p(0.0, 0.0),
            v(3.0, 4.0),
            Winding::CounterClockwise,
            s,
            s + 0.75,
        )
        .chord_area();
        assert!(
            (c.value() - reference.value()).abs() <= c.bound() + reference.bound(),
            "{s}"
        );
        let e = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), s, s + 0.75).chord_area();
        assert!(
            (e.value() - ellipse_ref.value()).abs() <= e.bound() + ellipse_ref.bound(),
            "{s}"
        );
    }
}

// --- whole loops from exact parameters (oracle/loop_areas.py) ------------------

/// One side of a loop: where it starts, where it ends, and its chord area
/// in the direction the loop runs (`ZERO` for a straight side).
struct Side {
    start: Point2,
    end: Point2,
    chord: SignedArea,
}

fn line(start: Point2, end: Point2) -> Side {
    Side {
        start,
        end,
        chord: SignedArea::ZERO,
    }
}

fn arc(start: Point2, end: Point2, chord: SignedArea) -> Side {
    Side { start, end, chord }
}

/// The loop rule of spec 1.1 over its sides: the polygon of all starts and
/// ends, then each chord area in cycle order.
fn loop_area(sides: &[Side]) -> SignedArea {
    let corners: Vec<Point2> = sides.iter().flat_map(|s| [s.start, s.end]).collect();
    sides
        .iter()
        .fold(SignedArea::polygon(&corners), |acc, s| acc.plus(s.chord))
}

/// The same loop run the other way: the sides in reverse order, each with its
/// ends swapped and its chord area reversed (sigma = -1).
fn reversed_loop(sides: &[Side]) -> Vec<Side> {
    sides
        .iter()
        .rev()
        .map(|s| Side {
            start: s.end,
            end: s.start,
            chord: s.chord.reversed(),
        })
        .collect()
}

/// `value` is within `bound + slack` of the closed form; `slack` allows the f64
/// angles in the arcs' domains (a domain end off by an ulp moves an arc's
/// area by at most `r^2` times it: `8 EPS r^2` per arc, written by the caller).
fn assert_loop(sides: &[Side], oracle: f64, slack: f64, name: &str) {
    let area = loop_area(sides);
    assert!(
        (area.value() - oracle).abs() <= area.bound() + slack,
        "{name}: {area:?} oracle {oracle:e}"
    );
    assert_eq!(area.winding(), Some(Winding::CounterClockwise), "{name}");
    let back = loop_area(&reversed_loop(sides));
    assert!(
        (back.value() + oracle).abs() <= back.bound() + slack,
        "{name} reversed: {back:?}"
    );
    assert_eq!(back.winding(), Some(Winding::Clockwise), "{name} reversed");
    // Starting the cycle at another side leaves the sign alone.
    let mut turned: Vec<Side> = sides
        .iter()
        .map(|s| Side {
            start: s.start,
            end: s.end,
            chord: s.chord,
        })
        .collect();
    turned.rotate_left(1);
    assert_eq!(
        loop_area(&turned).winding(),
        Some(Winding::CounterClockwise),
        "{name} rotated"
    );
}

fn ccw(centre: Point2, start: Vector2, dt: f64) -> SignedArea {
    circle(centre, start, Winding::CounterClockwise, 0.0, dt).chord_area()
}

/// Slot: radius 1, centres (0,0) and (4,0): line, half circle, line, half
/// circle. Area 2 r L + pi r^2 = 8 + pi (oracle SLOT_AREA 11.141592653589793).
#[test]
fn a_slot_has_the_right_area_and_sign_either_way_round() {
    let sides = [
        line(p(0., -1.), p(4., -1.)),
        arc(p(4., -1.), p(4., 1.), ccw(p(4., 0.), v(0., -1.), PI)),
        line(p(4., 1.), p(0., 1.)),
        arc(p(0., 1.), p(0., -1.), ccw(p(0., 0.), v(0., 1.), PI)),
    ];
    assert_loop(&sides, 11.141592653589793, 16.0 * EPS, "slot");
}

/// Half disc: radius 2, the arc over the diameter on the u axis; pi r^2 / 2
/// (oracle HALF_DISC_AREA 6.283185307179586).
#[test]
fn a_half_disc_has_the_right_area_and_sign_either_way_round() {
    let sides = [
        arc(p(2., 0.), p(-2., 0.), ccw(p(0., 0.), v(2., 0.), PI)),
        line(p(-2., 0.), p(2., 0.)),
    ];
    assert_loop(&sides, 6.283185307179586, 8.0 * EPS * 4.0, "half disc");
}

/// Lens: radius 5, centres (-3,0) and (3,0), corners (0, +-4). Each arc runs
/// through twice atan2(4, 3); oracle LENS_AREA 22.36476090008061
/// (2 r^2 acos(d/2r) - (d/2) sqrt(4 r^2 - d^2), d = 6).
#[test]
fn a_lens_has_the_right_area_and_sign_either_way_round() {
    let half_angle = 2.0 * 4.0_f64.atan2(3.0);
    let sides = [
        arc(
            p(0., -4.),
            p(0., 4.),
            ccw(p(-3., 0.), v(3., -4.), half_angle),
        ),
        arc(
            p(0., 4.),
            p(0., -4.),
            ccw(p(3., 0.), v(-3., 4.), half_angle),
        ),
    ];
    assert_loop(&sides, 22.36476090008061, 2.0 * 8.0 * EPS * 25.0, "lens");
}

/// Crescent: corners (+-3, 0); the lower side is an arc of radius 5 about
/// (0,-4) run clockwise, the upper side an arc of radius 15/4 about (0,-9/4)
/// run anticlockwise. Area seg(15/4) - seg(5), oracle CRESCENT_AREA
/// 2.2025612833155623. The lower arc's chord area is negative (a clockwise
/// arc), so it is subtracted without any special case.
#[test]
fn a_crescent_has_the_right_area_and_sign_either_way_round() {
    let outer = circle(
        p(0., -4.),
        v(-3., 4.),
        Winding::Clockwise,
        0.0,
        2.0 * 3.0_f64.atan2(4.0),
    )
    .chord_area();
    assert!(outer.value() < 0.0, "a clockwise arc has a negative area");
    let inner = ccw(p(0., -2.25), v(3., 2.25), 2.0 * 4.0_f64.atan2(3.0));
    let sides = [
        arc(p(-3., 0.), p(3., 0.), outer),
        arc(p(3., 0.), p(-3., 0.), inner),
    ];
    assert_loop(
        &sides,
        2.2025612833155623,
        8.0 * EPS * (25.0 + 14.0625),
        "crescent",
    );
}

/// Rounded rectangle 6 x 4 with corner radius 1: four lines and four quarter
/// arcs; W H - (4 - pi) r^2 = 20 + pi (oracle ROUNDED_RECT_AREA
/// 23.141592653589793).
#[test]
fn a_rounded_rectangle_has_the_right_area_and_sign_either_way_round() {
    let q = FRAC_PI_2;
    let sides = [
        line(p(1., 0.), p(5., 0.)),
        arc(p(5., 0.), p(6., 1.), ccw(p(5., 1.), v(0., -1.), q)),
        line(p(6., 1.), p(6., 3.)),
        arc(p(6., 3.), p(5., 4.), ccw(p(5., 3.), v(1., 0.), q)),
        line(p(5., 4.), p(1., 4.)),
        arc(p(1., 4.), p(0., 3.), ccw(p(1., 3.), v(0., 1.), q)),
        line(p(0., 3.), p(0., 1.)),
        arc(p(0., 1.), p(1., 0.), ccw(p(1., 1.), v(-1., 0.), q)),
    ];
    assert_loop(
        &sides,
        23.141592653589793,
        4.0 * 8.0 * EPS,
        "rounded rectangle",
    );
}

/// A stadium whose left end is half an ellipse (centre 0, start (0,1),
/// quarter (-3/2, 0)) and whose right end is a half circle of radius 1, 4
/// apart: 8 + 5 pi / 4 (oracle MIXED_STADIUM_AREA 11.926990816987242).
#[test]
fn a_stadium_with_an_elliptic_end_has_the_right_area() {
    let left = ellipse(p(0., 0.), v(0., 1.), v(-1.5, 0.), 0.0, PI).chord_area();
    let right = ccw(p(4., 0.), v(0., -1.), PI);
    let sides = [
        line(p(0., -1.), p(4., -1.)),
        arc(p(4., -1.), p(4., 1.), right),
        line(p(4., 1.), p(0., 1.)),
        arc(p(0., 1.), p(0., -1.), left),
    ];
    assert_loop(
        &sides,
        11.926990816987242,
        8.0 * EPS * (2.25 + 1.0),
        "mixed stadium",
    );
}
