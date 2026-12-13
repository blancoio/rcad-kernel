//! Checks of the documented `Curve` and `Surface` contracts, for tests of
//! every implementor, in this repository's crates and in `nurbs`.
//!
//! This is test support and is never published. Its checks panic when a
//! shape breaks the contract, which is what a test wants; each also has a
//! `*_fault` form that returns the first fault instead, so that the checks
//! themselves can be tested.
//!
//! The checks run against trait objects, because that is how topology holds
//! shapes.
//!
//! # How derivatives are checked
//!
//! Each derivative is compared with a finite difference of the derivative
//! one order below it, on each smooth piece of the shape separately. The
//! pieces are those between the shape's [breaks](geometry::Curve::breaks), and
//! every value is taken from the side that stays inside the piece, so no
//! difference ever straddles a knot.
//!
//! A difference with step `h` of a function `f` that is evaluated with
//! relative error about `eps` (`f64::EPSILON`) has two errors:
//!
//! - truncation, about `h^2 |f'''| / 6` for a central difference, and
//! - rounding, about `eps (|f| + |x| |f'|) / h`: the values of `f` carry
//!   `eps |f|`, and the point `x` carries `eps |x|`, which moves `f` by
//!   `|f'|` times that. Values smaller than `f64::MIN_POSITIVE` have an
//!   absolute error of that size instead, which is added too.
//!
//! The step is `STEP_REL` times the length `L` of the piece. A shape of size
//! `S` on a piece of length `L` has `|f'''|` about `S / L^3`, so the two
//! errors are equal at `h^3 = 6 eps L^3`, that is `h = 1.1e-5 L`, and the
//! result is accurate to about `2e-11 S / L`, relative to `|f'| ~ S / L`.
//! Both scale with the shape, which a fixed step and limit do not.
//!
//! The limit is `SAFETY` times a bound on the sum of the two errors. Rounding
//! is bounded as above. Truncation is measured rather than guessed: the same
//! difference at step `2h` has four times the truncation error, so the
//! difference between the two results is three times it. The measure is
//! capped at `TRUNCATION_CAP` of the largest derivative on the piece. That
//! cap is what keeps a missing break from being forgiven: a kink inside the
//! stencil makes the measure large, and without the cap the limit would grow
//! to cover it.
//!
//! A difference passes if its error is `<=` the limit; the comparison is
//! `within`, and NaN never passes.

use geometry::{BoundingBox, Curve, GeometryError, ParameterRange, Point3, Side, Surface, Vector3};
use std::fmt::Debug;

/// Slack for quantities that should agree up to rounding at a size of about
/// one.
pub const ROUNDING: f64 = 1e-12;

/// The finite-difference step as a fraction of the piece's parameter length:
/// the step at which truncation and rounding are equal, `(6 eps)^(1/3)`,
/// rounded.
const STEP_REL: f64 = 1e-5;

/// The relative error of one evaluation, as the checks assume it: two units
/// in the last place at the largest.
const NOISE: f64 = f64::EPSILON;

/// How far above the modelled error a difference may be before it fails:
/// room for the few extra roundings inside a real evaluation. A wrong
/// derivative is wrong by far more than this.
const SAFETY: f64 = 16.0;

/// The most that truncation may add to the limit, as a fraction of the
/// largest difference on the piece. Real shapes stay below `1e-9` of it per
/// full turn of an angle; an unlisted break is far above.
const TRUNCATION_CAP: f64 = 1e-8;

/// How many parameters, evenly spaced, are checked on each piece.
const SAMPLES: u32 = 32;

type Check = Result<(), String>;

/// True if `error` is within `limit`, with equal passing and NaN failing.
fn within(error: f64, limit: f64) -> bool {
    error <= limit
}

pub fn assert_near(actual: Vector3, expected: Vector3, error: f64, what: &str) {
    assert!(
        within((actual - expected).length(), error),
        "{what}: {actual:?} vs {expected:?}"
    );
}

pub fn assert_points_near(actual: Point3, expected: Point3, what: &str) {
    assert!(
        within((actual - expected).length(), ROUNDING),
        "{what}: {actual:?} vs {expected:?}"
    );
}

/// One finite-difference estimate of a derivative, and how far a claimed
/// value may be from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slope {
    pub parameter: f64,
    pub value: Vector3,
    pub limit: f64,
}

fn shape<T>(result: Result<T, GeometryError>, what: impl FnOnce() -> String) -> Result<T, String> {
    result.map_err(|error| format!("{}: {error:?}", what()))
}

fn from_origin(p: Point3) -> Vector3 {
    p - Point3::new(0.0, 0.0, 0.0)
}

/// The parameter `fraction` of the way along `range`, for a fraction in
/// `[0, 1]`. 1 is the end exactly, and no rounding goes past it.
fn at(range: ParameterRange, fraction: f64) -> f64 {
    if fraction == 1.0 {
        return range.end();
    }
    (range.start() + (range.end() - range.start()) * fraction).min(range.end())
}

/// The smooth pieces between `breaks`, which must be finite, ascending and
/// strictly inside `domain`.
fn split(domain: ParameterRange, breaks: &[f64]) -> Result<Vec<ParameterRange>, String> {
    let mut previous = domain.start();
    let mut pieces = Vec::new();
    let mut add = |end: f64| -> Check {
        pieces.push(shape(ParameterRange::new(previous, end), || {
            format!("breaks {breaks:?} must be ascending and inside {domain:?}")
        })?);
        previous = end;
        Ok(())
    };
    for &b in breaks {
        if b >= domain.end() {
            return Err(format!("break {b} is not inside {domain:?}"));
        }
        add(b)?;
    }
    add(domain.end())?;
    Ok(pieces)
}

/// The smooth pieces of a curve, in order.
pub fn curve_pieces(c: &dyn Curve) -> Result<Vec<ParameterRange>, String> {
    split(c.domain(), &c.breaks())
}

/// Both ends of `piece` exactly, their neighbouring floats, and points
/// between.
fn samples(piece: ParameterRange) -> Vec<f64> {
    let mut s: Vec<f64> = (0..SAMPLES)
        .map(|i| at(piece, f64::from(i) / f64::from(SAMPLES)))
        .collect();
    s.extend([
        piece.start().next_up(),
        piece.end().next_down(),
        piece.end(),
    ]);
    s
}

/// The side that stays inside `piece`: after, except at its end.
fn side_in(piece: ParameterRange, u: f64) -> Side {
    if u < piece.end() {
        Side::After
    } else {
        Side::Before
    }
}

/// The side before `u`, except at the start of `domain`, which nothing in the
/// domain is before.
fn before_in(domain: ParameterRange, u: f64) -> Side {
    if u > domain.start() {
        Side::Before
    } else {
        Side::After
    }
}

/// Just outside, and a whole domain length outside: where a periodic shape
/// that wrapped its parameter instead of rejecting it would succeed.
fn outside(range: ParameterRange) -> [f64; 7] {
    [
        range.start().next_down(),
        range.end().next_up(),
        range.start() - range.length(),
        range.end() + range.length(),
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NAN,
    ]
}

struct Raw {
    parameter: f64,
    value: Vector3,
    noise: f64,
    change: f64,
}

/// The slope of `f` at `x`, using only points in `piece`: central where `2h`
/// fits on both sides, otherwise one-sided.
fn raw_slope(
    piece: ParameterRange,
    x: f64,
    f: &dyn Fn(f64, Side) -> Result<Vector3, String>,
) -> Result<Raw, String> {
    let (start, end) = (piece.start(), piece.end());
    let h = STEP_REL * piece.length();
    let central = x - 2.0 * h >= start && x + 2.0 * h <= end;
    let forward = x + 4.0 * h <= end;
    let eval = |u: f64| f(u, side_in(piece, u));
    // The difference at step `s`, the largest value used and its weight in
    // rounding: a central difference sums two values over `2h`, a one-sided
    // one eight values' worth over `2h`.
    let difference = |s: f64| -> Result<(Vector3, f64, f64, f64), String> {
        if central {
            let (hi, lo) = (x + s, x - s);
            let (fh, fl) = (eval(hi)?, eval(lo)?);
            let step = (hi - lo) / 2.0;
            let d = (fh - fl) * (0.5 / step);
            Ok((d, fh.length().max(fl.length()), 1.0, step))
        } else {
            let x1 = x + if forward { s } else { -s };
            let t = x1 - x;
            let (f0, f1, f2) = (eval(x)?, eval(x1)?, eval(x + 2.0 * t)?);
            let d = (f1 * 4.0 - f0 * 3.0 - f2) * (0.5 / t);
            let top = f0.length().max(f1.length()).max(f2.length());
            Ok((d, top, 4.0, t.abs()))
        }
    };
    let (d1, top, weight, step) = difference(h)?;
    let (d2, ..) = difference(2.0 * h)?;
    // Values below `f64::MIN_POSITIVE` have an absolute, not relative, error.
    let noise = weight * (NOISE * (top + x.abs() * d1.length()) + f64::MIN_POSITIVE) / step;
    Ok(Raw {
        parameter: x,
        value: d1,
        noise,
        change: (d2 - d1).length() / 3.0,
    })
}

/// The slope of `f` at each of the [`samples`] of `piece`, with limits.
/// `f(u, side)` is the function at `u` from `side`.
fn slopes_along(
    piece: ParameterRange,
    f: &dyn Fn(f64, Side) -> Result<Vector3, String>,
) -> Result<Vec<Slope>, String> {
    let raw: Vec<Raw> = samples(piece)
        .into_iter()
        .map(|x| raw_slope(piece, x, f))
        .collect::<Result<_, _>>()?;
    let largest = raw.iter().map(|r| r.value.length()).fold(0.0, f64::max);
    Ok(raw
        .into_iter()
        .map(|r| Slope {
            parameter: r.parameter,
            value: r.value,
            limit: SAFETY * (r.noise + r.change.min(TRUNCATION_CAP * largest)),
        })
        .collect())
}

/// The finite-difference estimates of `C^(k)` on `piece`, from `C^(k-1)`,
/// with the limit each claimed value must be within.
pub fn curve_slopes(c: &dyn Curve, k: usize, piece: ParameterRange) -> Result<Vec<Slope>, String> {
    slopes_along(piece, &|u, side| curve_value(c, u, k - 1, side))
}

fn curve_value(c: &dyn Curve, u: f64, k: usize, side: Side) -> Result<Vector3, String> {
    let d = shape(c.derivatives_from(u, k, side), || {
        format!("C^({k}) at {u} from {side:?}")
    })?;
    if k == 0 {
        Ok(from_origin(d.point()))
    } else {
        d.get(k).ok_or_else(|| format!("no C^({k}) at {u}"))
    }
}

fn compare(actual: Vector3, slope: &Slope, what: impl FnOnce() -> String) -> Check {
    let error = (actual - slope.value).length();
    if within(error, slope.limit) {
        Ok(())
    } else {
        Err(format!(
            "{}: {actual:?} vs {:?}, off by {error:e} where {:e} is allowed",
            what(),
            slope.value,
            slope.limit
        ))
    }
}

/// Rounding slack for positions of the given largest coordinate: absolute at
/// small sizes, and a few units in the last place at large ones.
fn pad_for(points: &[Point3]) -> f64 {
    let largest = points
        .iter()
        .flat_map(|p| [p.x.abs(), p.y.abs(), p.z.abs()])
        .fold(0.0, f64::max);
    ROUNDING.max(8.0 * f64::EPSILON * largest)
}

fn assert_out_of_domain<T: Debug>(
    result: Result<T, GeometryError>,
    outside: f64,
    expected_domain: ParameterRange,
) -> Check {
    match result {
        // Bits, so that NaN equals itself.
        Err(GeometryError::ParameterOutOfDomain { parameter, domain })
            if parameter.to_bits() == outside.to_bits() && domain == expected_domain =>
        {
            Ok(())
        }
        other => Err(format!(
            "{outside} is outside {expected_domain:?}, got {other:?}"
        )),
    }
}

/// An absurd order, such as a negative number cast by an FFI caller, must be
/// an error and not an attempt to allocate that many derivatives.
fn assert_rejects_absurd_order<T: Debug>(result: Result<T, GeometryError>) -> Check {
    match result {
        Err(GeometryError::UnsupportedDerivativeOrder {
            requested: usize::MAX,
            ..
        }) => Ok(()),
        other => Err(format!("order usize::MAX gave {other:?}")),
    }
}

/// The box must hold every sample, and each side must be reached to within
/// `looseness` by some sample. Samples can miss an extremum of a curved
/// shape, so those must also pin exact boxes in their own tests.
fn check_box(b: BoundingBox, points: &[Point3], looseness: f64) -> Check {
    let p = pad_for(points);
    let pad = Vector3::new(p, p, p);
    let padded = shape(
        BoundingBox::from_corners(b.min() - pad, b.max() + pad),
        || "box".to_string(),
    )?;
    for q in points {
        if !padded.contains(*q) {
            return Err(format!("{q:?} outside {b:?}"));
        }
    }
    for axis in [|p: Point3| p.x, |p: Point3| p.y, |p: Point3| p.z] {
        let lo = points.iter().map(|p| axis(*p)).fold(f64::MAX, f64::min);
        let hi = points.iter().map(|p| axis(*p)).fold(f64::MIN, f64::max);
        if !within(lo - axis(b.min()), looseness) {
            return Err(format!("loose min: {b:?}"));
        }
        if !within(axis(b.max()) - hi, looseness) {
            return Err(format!("loose max: {b:?}"));
        }
    }
    Ok(())
}

/// Checks `c` with derivatives up to `max_order`, each against a finite
/// difference of the order below, panicking at the first fault.
pub fn check_curve(c: &dyn Curve, max_order: usize, box_looseness: f64) {
    if let Some(fault) = curve_fault(c, max_order, box_looseness) {
        panic!("{fault}");
    }
}

/// As [`check_curve`], returning the first fault instead of panicking.
pub fn curve_fault(c: &dyn Curve, max_order: usize, box_looseness: f64) -> Option<String> {
    try_curve(c, max_order, box_looseness).err()
}

fn try_curve(c: &dyn Curve, max_order: usize, box_looseness: f64) -> Check {
    if max_order < 2 {
        return Err("the contract requires order 2".to_string());
    }
    let domain = c.domain();
    let pieces = curve_pieces(c)?;

    let mut points = Vec::new();
    for piece in &pieces {
        let us = samples(*piece);
        for &u in &us {
            let side = side_in(*piece, u);
            let p = shape(c.evaluate(u), || format!("evaluate({u})"))?;
            points.push(p);
            for order in 0..=max_order {
                let d = shape(c.derivatives_from(u, order, side), || {
                    format!("order {order} at {u} from {side:?}")
                })?;
                if d.point() != p {
                    return Err(format!("order {order} at {u}: point differs"));
                }
            }
        }
        for k in 1..=max_order {
            let slopes = curve_slopes(c, k, *piece)?;
            for (&u, slope) in us.iter().zip(&slopes) {
                for order in k..=max_order {
                    let what = || format!("C^({k}) of order {order} at {u}");
                    let d = shape(c.derivatives_from(u, order, side_in(*piece, u)), what)?;
                    let actual = d.get(k).ok_or_else(|| format!("no {}", what()))?;
                    compare(actual, slope, what)?;
                }
            }
        }
    }
    check_curve_breaks(c, &pieces, max_order)?;
    check_box(
        shape(c.bounding_box(), || "box".to_string())?,
        &points,
        box_looseness,
    )?;

    assert_rejects_absurd_order(c.derivatives(domain.start(), usize::MAX))?;
    for u in outside(domain) {
        assert_out_of_domain(c.evaluate(u), u, domain)?;
        for order in 0..=max_order {
            assert_out_of_domain(c.derivatives(u, order), u, domain)?;
        }
    }
    Ok(())
}

/// At a break the shape is continuous and `derivatives` is the `After` limit.
fn check_curve_breaks(c: &dyn Curve, pieces: &[ParameterRange], max_order: usize) -> Check {
    for piece in pieces.iter().skip(1) {
        let b = piece.start();
        let before = shape(c.derivatives_from(b, 0, Side::Before), || {
            "break".to_string()
        })?;
        let after = shape(c.derivatives_from(b, 0, Side::After), || {
            "break".to_string()
        })?;
        let pad = pad_for(&[before.point(), after.point()]);
        if !within((before.point() - after.point()).length(), pad) {
            return Err(format!("not continuous at the break {b}"));
        }
        let plain = shape(c.derivatives(b, max_order), || "break".to_string())?;
        let limit = shape(c.derivatives_from(b, max_order, Side::After), || {
            "break".to_string()
        })?;
        if plain != limit {
            return Err(format!(
                "derivatives at the break {b} are not the After limit"
            ));
        }
    }
    Ok(())
}

/// As [`check_curve`], also checking every mixed partial from both
/// directions and the normal against `S_u × S_v`.
pub fn check_surface(s: &dyn Surface, max_order: usize, box_looseness: f64) {
    check_surface_with_band(s, max_order, box_looseness, 0.0);
}

/// As [`check_surface`], returning the first fault instead of panicking.
pub fn surface_fault(s: &dyn Surface, max_order: usize, box_looseness: f64) -> Option<String> {
    surface_fault_with_band(s, max_order, box_looseness, 0.0)
}

/// As [`check_surface`], but a surface may call its normal undefined where
/// `|S_u × S_v|` is at most `band * max(|S_u|, |S_v|)`, however far that is
/// above [`ROUNDING`]. Exactly at the band is waived.
///
/// A surface whose cross product shrinks with its radius, such as a sphere
/// near a pole or a cone near its apex, has `|S_u × S_v| = size * r`, so with
/// `band` the linear tolerance the waiver is `r <= band`: the rule such a
/// surface states for its undefined normal. A normal that is returned is
/// still held to `S_u × S_v`, and an exactly zero cross product still
/// requires an undefined normal. A negative or NaN `band` is 0, which is
/// [`check_surface`].
pub fn check_surface_with_band(s: &dyn Surface, max_order: usize, box_looseness: f64, band: f64) {
    if let Some(fault) = surface_fault_with_band(s, max_order, box_looseness, band) {
        panic!("{fault}");
    }
}

/// As [`check_surface_with_band`], returning the first fault instead of
/// panicking.
pub fn surface_fault_with_band(
    s: &dyn Surface,
    max_order: usize,
    box_looseness: f64,
    band: f64,
) -> Option<String> {
    try_surface(s, max_order, box_looseness, band).err()
}

fn surface_value(
    s: &dyn Surface,
    (u, v): (f64, f64),
    (i, j): (usize, usize),
    (us, vs): (Side, Side),
) -> Result<Vector3, String> {
    let d = shape(s.derivatives_from(u, v, i + j, us, vs), || {
        format!("S^({i}, {j}) at ({u}, {v}) from {us:?}, {vs:?}")
    })?;
    if i + j == 0 {
        Ok(from_origin(d.point()))
    } else {
        d.get(i, j)
            .ok_or_else(|| format!("no S^({i}, {j}) at ({u}, {v})"))
    }
}

fn try_surface(s: &dyn Surface, max_order: usize, box_looseness: f64, band: f64) -> Check {
    if max_order < 2 {
        return Err("the contract requires order 2".to_string());
    }
    let (u_domain, v_domain) = (s.u_domain(), s.v_domain());
    let u_pieces = split(u_domain, &s.u_breaks())?;
    let v_pieces = split(v_domain, &s.v_breaks())?;
    let partials: Vec<(usize, usize)> = (1..=max_order)
        .flat_map(|total| (0..=total).map(move |j| (total - j, j)))
        .collect();

    let mut points = Vec::new();
    for &up in &u_pieces {
        for &vp in &v_pieces {
            let (us, vs) = (samples(up), samples(vp));
            for &u in &us {
                for &v in &vs {
                    let sides = (side_in(up, u), side_in(vp, v));
                    let p = shape(s.evaluate(u, v), || format!("evaluate({u}, {v})"))?;
                    points.push(p);
                    for order in 0..=max_order {
                        let d = shape(s.derivatives_from(u, v, order, sides.0, sides.1), || {
                            format!("order {order} at ({u}, {v})")
                        })?;
                        if d.point() != p {
                            return Err(format!("order {order} at ({u}, {v}): point differs"));
                        }
                    }
                    check_normal(s, u, v, band)?;
                }
            }
            for &v in &vs {
                let vside = side_in(vp, v);
                for &(i, j) in partials.iter().filter(|(i, _)| *i > 0) {
                    let slopes = slopes_along(up, &|u, side| {
                        surface_value(s, (u, v), (i - 1, j), (side, vside))
                    })?;
                    for (&u, slope) in us.iter().zip(&slopes) {
                        let sides = (side_in(up, u), vside);
                        for order in (i + j)..=max_order {
                            let what = || format!("S^({i}, {j}) of order {order} at ({u}, {v})");
                            let d = shape(s.derivatives_from(u, v, order, sides.0, sides.1), what)?;
                            let actual = d.get(i, j).ok_or_else(|| format!("no {}", what()))?;
                            compare(actual, slope, what)?;
                        }
                    }
                }
            }
            for &u in &us {
                let uside = side_in(up, u);
                for &(i, j) in partials.iter().filter(|(_, j)| *j > 0) {
                    let slopes = slopes_along(vp, &|v, side| {
                        surface_value(s, (u, v), (i, j - 1), (uside, side))
                    })?;
                    for (&v, slope) in vs.iter().zip(&slopes) {
                        let sides = (uside, side_in(vp, v));
                        for order in (i + j)..=max_order {
                            let what = || format!("S^({i}, {j}) of order {order} at ({u}, {v})");
                            let d = shape(s.derivatives_from(u, v, order, sides.0, sides.1), what)?;
                            let actual = d.get(i, j).ok_or_else(|| format!("no {}", what()))?;
                            compare(actual, slope, what)?;
                        }
                    }
                }
            }
        }
    }
    check_surface_breaks(s, &u_pieces, &v_pieces, max_order)?;
    check_box(
        shape(s.bounding_box(), || "box".to_string())?,
        &points,
        box_looseness,
    )?;

    assert_rejects_absurd_order(s.derivatives(u_domain.start(), v_domain.start(), usize::MAX))?;
    let check_outside = |u: f64, v: f64, bad: f64, domain: ParameterRange| -> Check {
        assert_out_of_domain(s.evaluate(u, v), bad, domain)?;
        assert_out_of_domain(s.normal(u, v), bad, domain)?;
        for order in 0..=max_order {
            assert_out_of_domain(s.derivatives(u, v, order), bad, domain)?;
        }
        Ok(())
    };
    for fraction in [0.0, 0.5, 1.0] {
        for u in outside(u_domain) {
            check_outside(u, at(v_domain, fraction), u, u_domain)?;
        }
        for v in outside(v_domain) {
            check_outside(at(u_domain, fraction), v, v, v_domain)?;
        }
    }
    Ok(())
}

/// On a break line the surface is continuous and `derivatives` is the
/// `After` limit in both parameters.
fn check_surface_breaks(
    s: &dyn Surface,
    u_pieces: &[ParameterRange],
    v_pieces: &[ParameterRange],
    max_order: usize,
) -> Check {
    let (u_domain, v_domain) = (s.u_domain(), s.v_domain());
    let u_lines = u_pieces.iter().skip(1).map(|p| p.start());
    let v_lines = v_pieces.iter().skip(1).map(|p| p.start());
    let mut places = Vec::new();
    for b in u_lines {
        places.extend((0..=SAMPLES).map(|i| (b, at(v_domain, f64::from(i) / f64::from(SAMPLES)))));
    }
    for b in v_lines {
        places.extend((0..=SAMPLES).map(|i| (at(u_domain, f64::from(i) / f64::from(SAMPLES)), b)));
    }
    for (u, v) in places {
        let b = (before_in(u_domain, u), before_in(v_domain, v));
        let a = (side_in(u_domain, u), side_in(v_domain, v));
        let before = shape(s.derivatives_from(u, v, 0, b.0, b.1), || {
            "break".to_string()
        })?;
        let after = shape(s.derivatives_from(u, v, 0, a.0, a.1), || {
            "break".to_string()
        })?;
        let pad = pad_for(&[before.point(), after.point()]);
        if !within((before.point() - after.point()).length(), pad) {
            return Err(format!("not continuous at the break ({u}, {v})"));
        }
        let plain = shape(s.derivatives(u, v, max_order), || "break".to_string())?;
        let limit = shape(s.derivatives_from(u, v, max_order, a.0, a.1), || {
            "break".to_string()
        })?;
        if plain != limit {
            return Err(format!(
                "derivatives at the break ({u}, {v}) are not the After limit"
            ));
        }
    }
    Ok(())
}

/// The normal must be along `S_u × S_v`, and undefined where that is zero.
/// Where it is only within rounding of zero, either answer is accepted, and
/// where `|S_u × S_v|` is within `band` of zero (see
/// [`check_surface_with_band`]) it may be undefined.
fn check_normal(s: &dyn Surface, u: f64, v: f64, band: f64) -> Check {
    let d = shape(s.derivatives(u, v, 1), || format!("normal at ({u}, {v})"))?;
    let (Some(su), Some(sv)) = (d.get(1, 0), d.get(0, 1)) else {
        return Err(format!("no first partials at ({u}, {v})"));
    };
    let cross = su.cross(sv);
    let normal = s.normal(u, v);
    let undefined = Err(GeometryError::UndefinedNormal { u, v });
    if cross == Vector3::ZERO {
        if normal != undefined {
            return Err(format!(
                "normal at ({u}, {v}) should be undefined: {normal:?}"
            ));
        }
    } else if cross.length() <= ROUNDING {
        if !(normal.is_ok() || normal == undefined) {
            return Err(format!("normal at ({u}, {v}): {normal:?}"));
        }
    } else if normal == undefined && cross.length() <= band_limit(band, su, sv) {
        // Waived: the surface calls it undefined within its stated band.
    } else {
        let expected = cross * (1.0 / cross.length());
        let what = || format!("normal at ({u}, {v})");
        let got = shape(normal, what)?;
        if !within((got - expected).length(), ROUNDING) {
            return Err(format!("{}: {got:?} vs {expected:?}", what()));
        }
    }
    Ok(())
}

/// `band * max(|S_u|, |S_v|)`, with a negative or NaN band taken as 0.
fn band_limit(band: f64, su: Vector3, sv: Vector3) -> f64 {
    // `band > 0.0` is false for NaN.
    let band = if band > 0.0 { band } else { 0.0 };
    band * su.length().max(sv.length())
}

#[cfg(test)]
mod tests {
    use super::within;

    #[test]
    fn the_limit_itself_passes_and_the_next_float_fails() {
        for limit in [1e-12, 1.0, 3e7] {
            assert!(within(limit, limit));
            assert!(within(limit.next_down(), limit));
            assert!(!within(limit.next_up(), limit));
        }
        assert!(within(0.0, 0.0));
        assert!(!within(f64::NAN, 1.0));
        assert!(!within(1.0, f64::NAN));
    }
}
