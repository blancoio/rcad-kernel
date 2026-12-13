//! S8a-2 boundaries for `chord_area`: tiny arcs (the absolute bound may exceed
//! the value), the full turn, and the ends of the dynamic range.
//!
//! Oracles: `oracle/chord_area.py` (80-digit series for `sin`, exact f64 `dt`).

use geometry::{Circle2, Ellipse2, ParameterRange, Point2, Vector2, Winding};
use numeric::Tolerance;
use std::f64::consts::{PI, TAU};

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

/// A tiny arc has a tiny area, below its own bound: the bound is absolute
/// (spec 3), because only the loop's total is judged. The value is still
/// within the bound of the oracle (dt = 2^-30: dt^3/12 = 6.7e-29).
#[test]
fn a_short_arc_is_sound_and_its_bound_is_small_in_absolute_terms() {
    let dt = pow2(-30);
    let got = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::CounterClockwise, 0.0, dt).chord_area();
    let oracle = 6.731613057885967e-29; // oracle TINY
    assert!((got.value() - oracle).abs() <= got.bound(), "{got:?}");
    assert!(got.bound() < 1e-20, "bound {:e}", got.bound());
    // Alone, a short arc may be below its own bound (`None`); it is never
    // the wrong way round.
    assert!(matches!(
        got.winding(),
        None | Some(Winding::CounterClockwise)
    ));
}

/// Beyond the range, the answer may be a refusal (`None`) but never the wrong
/// sign, and nothing panics.
#[test]
fn overflow_and_underflow_never_give_the_wrong_sign() {
    for k in [-540, -520, 520, 540] {
        let r = 2.0_f64.powi(k);
        let ccw = circle(p(0.0, 0.0), v(r, 0.0), Winding::CounterClockwise, 0.0, PI).chord_area();
        assert!(
            matches!(ccw.winding(), None | Some(Winding::CounterClockwise)),
            "k = {k}"
        );
        let cw = circle(p(0.0, 0.0), v(r, 0.0), Winding::Clockwise, 0.0, PI).chord_area();
        assert!(
            matches!(cw.winding(), None | Some(Winding::Clockwise)),
            "k = {k}"
        );
    }
}

/// The same tiny arc at radius 1/8 (oracle chord_area(1/64, 2^-30) =
/// 1.0518145402946823e-30) and on an ellipse (k = 6, 2^-30: 6/2 * dt^3/6 =
/// dt^3 / 2 = 4.0389678347315804e-28, derived by the series in
/// `oracle/chord_area.py`). Sound, and the bound stays absolute and small.
#[test]
fn tiny_arcs_of_other_sizes_are_sound() {
    let dt = pow2(-30);
    let eighth = circle(
        p(0.0, 0.0),
        v(0.125, 0.0),
        Winding::CounterClockwise,
        0.0,
        dt,
    )
    .chord_area();
    assert!(
        (eighth.value() - 1.0518145402946823e-30).abs() <= eighth.bound(),
        "{eighth:?}"
    );
    assert!(eighth.bound() < 1e-22, "{eighth:?}");
    let e = ellipse(p(0.0, 0.0), v(3.0, 0.0), v(1.0, 2.0), 0.0, dt).chord_area();
    assert!(
        (e.value() - 4.0389678347315804e-28).abs() <= e.bound(),
        "{e:?}"
    );
    assert!(e.bound() < 1e-20, "{e:?}");
}

/// A tiny arc never certifies the wrong way: anticlockwise gives `None` or
/// anticlockwise, clockwise gives `None` or clockwise.
#[test]
fn a_tiny_arc_is_never_certified_the_wrong_way() {
    for e in [-60, -45, -30, -20, -10] {
        let dt = pow2(e);
        let up = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::CounterClockwise, 0.0, dt).chord_area();
        let down = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::Clockwise, 0.0, dt).chord_area();
        assert!(
            matches!(up.winding(), None | Some(Winding::CounterClockwise)),
            "2^{e}"
        );
        assert!(
            matches!(down.winding(), None | Some(Winding::Clockwise)),
            "2^{e}"
        );
        assert!(
            up.value() >= 0.0 && down.value() <= 0.0,
            "2^{e}: {up:?} {down:?}"
        );
    }
}

/// The longest legal domain, a full turn, and the f64 just under it: both are
/// sound against `k/2 (dt - sin dt)` at the exact dt (oracle row UNIT_FULL
/// 3.141592653589793). The area is stationary at a full turn (its derivative
/// in dt, k/2 (1 - cos dt), is 0 there), so the predecessor gives pi too.
#[test]
fn the_full_turn_and_its_predecessor_are_sound() {
    let under = f64::from_bits(TAU.to_bits() - 1);
    for dt in [TAU, under] {
        let got = circle(p(0.0, 0.0), v(1.0, 0.0), Winding::CounterClockwise, 0.0, dt).chord_area();
        let slack = 2.0 * EPS * PI;
        assert!(
            (got.value() - PI).abs() <= got.bound() + slack,
            "{dt:e}: {got:?}"
        );
        assert_eq!(got.winding(), Some(Winding::CounterClockwise));
    }
}

/// Well inside the range (radius 2^+-450: areas 2^+-900) the sign is certified
/// and the value is a power-of-two multiple of the unit one.
#[test]
fn well_inside_the_range_the_sign_is_certified() {
    for k in [-450, 450] {
        let r = pow2(k);
        let up = circle(p(0.0, 0.0), v(r, 0.0), Winding::CounterClockwise, 0.0, PI).chord_area();
        let down = circle(p(0.0, 0.0), v(r, 0.0), Winding::Clockwise, 0.0, PI).chord_area();
        assert_eq!(up.winding(), Some(Winding::CounterClockwise), "k = {k}");
        assert_eq!(down.winding(), Some(Winding::Clockwise), "k = {k}");
    }
}

/// An ellipse at the ends of the range: never wrong, never a panic.
#[test]
fn an_ellipse_at_the_range_ends_never_gives_the_wrong_sign() {
    for k in [-540, -520, 520, 540] {
        let s = 2.0_f64.powi(k);
        let up = ellipse(p(0.0, 0.0), v(3.0 * s, 0.0), v(s, 2.0 * s), 0.0, PI).chord_area();
        let down = ellipse(p(0.0, 0.0), v(3.0 * s, 0.0), v(s, -2.0 * s), 0.0, PI).chord_area();
        assert!(
            matches!(up.winding(), None | Some(Winding::CounterClockwise)),
            "k = {k}"
        );
        assert!(
            matches!(down.winding(), None | Some(Winding::Clockwise)),
            "k = {k}"
        );
    }
}

// --- underflow in `k = start x quarter` -------------------------------------

/// With `start = (2^-540, 0)`, the products in `k` are `2^-1080`, below half
/// the smallest subnormal, so `k` rounds to 0 and the value is 0. The exact
/// area of the half disc is `pi/2 * 2^-1080 > 0`, so a sound bound must be
/// above 0, which only the bound's `eta` term can give: the `gamma` term is
/// `gamma(8) * 0`. The sign is refused, never guessed.
#[test]
fn an_underflowing_k_still_has_a_positive_bound() {
    let r = pow2(-540);
    let arcs = [
        circle(p(0.0, 0.0), v(r, 0.0), Winding::CounterClockwise, 0.0, PI).chord_area(),
        circle(p(1.0, 1.0), v(0.0, r), Winding::Clockwise, 0.0, PI).chord_area(),
        ellipse(p(0.0, 0.0), v(r, 0.0), v(0.0, r), 0.0, PI).chord_area(),
        ellipse(p(0.0, 0.0), v(r, 0.0), v(0.0, -r), 0.5, TAU - 0.5).chord_area(),
    ];
    for area in arcs {
        assert_eq!(area.value(), 0.0, "{area:?}");
        assert!(area.bound() > 0.0, "{area:?}");
        assert_eq!(area.winding(), None, "{area:?}");
    }
}

// --- the bound is the documented formula ------------------------------------

const U: f64 = 1.0 / 9_007_199_254_740_992.0; // 2^-53
const ETA: f64 = 5e-324; // 2^-1074

fn gamma(n: f64) -> f64 {
    n * U / (1.0 - n * U)
}

/// `chord_area` documents `bound = 0.5 gamma(8) Mk (|dt| + |sin dt|) + 4 eta`,
/// `Mk = |s.u q.v| + |s.v q.u|`. Small integer vectors and dyadic domains make
/// `Mk` and `dt` exact, so the formula is checked bit for bit, with the same
/// `sin` the library calls: the count 8 and the `4 eta` are both pinned.
#[test]
fn the_bound_is_the_documented_formula() {
    // (area, Mk worked by hand, dt)
    let cases = [
        // start (2, 0), anticlockwise: quarter (0, 2); Mk = |2*2| + |0*0|.
        (
            circle(
                p(5.0, -3.0),
                v(2.0, 0.0),
                Winding::CounterClockwise,
                0.0,
                1.5,
            )
            .chord_area(),
            4.0,
            1.5_f64,
        ),
        // start (3, 4), clockwise: quarter (4, -3); Mk = |3*-3| + |4*4|.
        (
            circle(p(0.0, 0.0), v(3.0, 4.0), Winding::Clockwise, -1.0, 2.0).chord_area(),
            25.0,
            3.0,
        ),
        // start (1, 2), quarter (-3, 1); Mk = |1*1| + |2*-3|.
        (
            ellipse(p(0.0, 0.0), v(1.0, 2.0), v(-3.0, 1.0), 0.25, 2.0).chord_area(),
            7.0,
            1.75,
        ),
    ];
    for (area, mk, dt) in cases {
        let s = dt.sin();
        let expected = 0.5 * gamma(8.0) * mk * (dt + s.abs()) + 4.0 * ETA;
        assert_eq!(
            area.bound().to_bits(),
            expected.to_bits(),
            "{area:?}: expected bound {expected:e}"
        );
    }
}
