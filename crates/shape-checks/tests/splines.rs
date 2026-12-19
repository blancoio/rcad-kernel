//! The checks on shapes made of smooth pieces, with a jump in the third
//! derivative at a knot, at very different sizes.
//!
//! Each shape here is correct, so the checks must accept it, and each wrong
//! variant must be rejected at every size: a limit scaled to the shape must
//! not become a limit that nothing can fail.

use geometry::{
    BoundingBox, Curve, CurveDerivatives, GeometryError, ParameterRange, Point3, Side, Surface,
    SurfaceDerivatives, Vector3,
};
use shape_checks::{
    check_curve, check_surface, curve_fault, curve_pieces, curve_slopes, surface_fault,
};
use std::any::Any;

/// Spline size (the length of its unit) and parameter scale (the length of
/// its domain per knot interval). Sizes run from a micrometre-scale part to a
/// ship; parameter scales from 1e-3 to 1e3.
const SIZES: [(f64, f64); 7] = [
    (1.0, 1.0),
    (1e-3, 1.0),
    (1e4, 1.0),
    (1.0, 1e-3),
    (1.0, 1e3),
    (1e-3, 1e3),
    (1e4, 1e-3),
];

const MAX_ORDER: usize = 4;

/// `size * g(u / param)` for `u` in `[0, 2 param]`, where `g(t)` is
/// `(t, y(t), t^2 / 2)` and `y` is a cubic spline with a knot at `t = 1`:
/// `y = t^3 / 6` before it and `t^3 / 6 + 2 (t - 1)^3` after it. Position and
/// the first two derivatives are continuous there; `y'''` jumps from 1 to 13.
struct Spline {
    size: f64,
    param: f64,
    lists_breaks: bool,
}

impl Spline {
    fn new(size: f64, param: f64) -> Self {
        Self {
            size,
            param,
            lists_breaks: true,
        }
    }

    /// The `k`-th derivative at `u`, from the side `after`.
    fn derivative(&self, u: f64, k: usize, after: bool) -> Vector3 {
        let t = u / self.param;
        let past = t > 1.0 || (t == 1.0 && after);
        let e = if past { t - 1.0 } else { 0.0 };
        let jump = if past { 12.0 } else { 0.0 };
        let (x, y, z) = match k {
            0 => (t, t * t * t / 6.0 + 2.0 * e * e * e, t * t / 2.0),
            1 => (1.0, t * t / 2.0 + 6.0 * e * e, t),
            2 => (0.0, t + 12.0 * e, 1.0),
            3 => (0.0, 1.0 + jump, 0.0),
            _ => (0.0, 0.0, 0.0),
        };
        Vector3::new(x, y, z) * (self.size / self.param.powi(k as i32))
    }

    fn at(&self, u: f64, order: usize, after: bool) -> Result<CurveDerivatives, GeometryError> {
        self.domain().check(u)?;
        if order > MAX_ORDER {
            return Err(GeometryError::UnsupportedDerivativeOrder {
                requested: order,
                max: MAX_ORDER,
            });
        }
        let p = self.derivative(u, 0, after);
        CurveDerivatives::from_fn(Point3::new(p.x, p.y, p.z), order, |k| {
            self.derivative(u, k, after)
        })
    }
}

fn corner(size: f64) -> BoundingBox {
    BoundingBox::from_corners(
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(2.0 * size, 3.4 * size, 2.0 * size),
    )
    .unwrap()
}

impl Curve for Spline {
    fn moved(
        &self,
        _: &geometry::RigidTransform,
    ) -> Result<std::sync::Arc<dyn geometry::Curve + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not moved in this test")
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn domain(&self) -> ParameterRange {
        ParameterRange::new(0.0, 2.0 * self.param).unwrap()
    }

    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        Ok(self.at(u, 0, u < self.domain().end())?.point())
    }

    fn derivatives(&self, u: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        self.at(u, order, u < self.domain().end())
    }

    fn derivatives_from(
        &self,
        u: f64,
        order: usize,
        side: Side,
    ) -> Result<CurveDerivatives, GeometryError> {
        self.domain().check(u)?;
        let leaves = match side {
            Side::After => u == self.domain().end(),
            Side::Before => u == 0.0,
        };
        if leaves {
            return Err(GeometryError::SideOutOfDomain { parameter: u, side });
        }
        self.at(u, order, side == Side::After)
    }

    fn breaks(&self) -> Vec<f64> {
        if self.lists_breaks {
            vec![self.param]
        } else {
            Vec::new()
        }
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Ok(corner(self.size))
    }

    fn restricted(
        &self,
        _: geometry::ParameterRange,
        _: numeric::Tolerance,
    ) -> Result<std::sync::Arc<dyn Curve + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not restricted in this test")
    }
}

/// A curve with one derivative made wrong: scaled by `1 + relative` and
/// shifted by `bias`, everywhere or only at one parameter.
struct Wrong<'a> {
    inner: &'a dyn Curve,
    order: usize,
    relative: f64,
    bias: Vector3,
    only_at: Option<f64>,
}

impl<'a> Wrong<'a> {
    fn scaled(inner: &'a dyn Curve, order: usize, relative: f64) -> Self {
        Self {
            inner,
            order,
            relative,
            bias: Vector3::ZERO,
            only_at: None,
        }
    }

    fn shifted(inner: &'a dyn Curve, order: usize, bias: Vector3, at: f64) -> Self {
        Self {
            inner,
            order,
            relative: 0.0,
            bias,
            only_at: Some(at),
        }
    }

    fn change(
        &self,
        u: f64,
        n: usize,
        d: CurveDerivatives,
    ) -> Result<CurveDerivatives, GeometryError> {
        CurveDerivatives::from_fn(d.point(), n, |k| {
            let v = d.get(k).unwrap();
            if k == self.order && self.only_at.is_none_or(|at| at == u) {
                v * (1.0 + self.relative) + self.bias
            } else {
                v
            }
        })
    }
}

impl Curve for Wrong<'_> {
    fn moved(
        &self,
        _: &geometry::RigidTransform,
    ) -> Result<std::sync::Arc<dyn geometry::Curve + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not moved in this test")
    }

    // It borrows, so it can't be `self`. No record, as for any unknown shape.
    fn as_any(&self) -> &dyn Any {
        &()
    }

    fn domain(&self) -> ParameterRange {
        self.inner.domain()
    }

    fn evaluate(&self, u: f64) -> Result<Point3, GeometryError> {
        self.inner.evaluate(u)
    }

    fn derivatives(&self, u: f64, order: usize) -> Result<CurveDerivatives, GeometryError> {
        self.change(u, order, self.inner.derivatives(u, order)?)
    }

    fn derivatives_from(
        &self,
        u: f64,
        order: usize,
        side: Side,
    ) -> Result<CurveDerivatives, GeometryError> {
        self.change(u, order, self.inner.derivatives_from(u, order, side)?)
    }

    fn breaks(&self) -> Vec<f64> {
        self.inner.breaks()
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.inner.bounding_box()
    }

    fn restricted(
        &self,
        _: geometry::ParameterRange,
        _: numeric::Tolerance,
    ) -> Result<std::sync::Arc<dyn Curve + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not restricted in this test")
    }
}

/// The fixed-step check this crate replaces, for the curves here: a central
/// difference with step 1e-5 against a limit of 1e-6, with no regard to
/// breaks. True if it finds a fault.
fn old_check_finds_fault(c: &dyn Curve, max_order: usize) -> bool {
    const H: f64 = 1e-5;
    const LIMIT: f64 = 1e-6;
    let d = c.domain();
    let value = |u: f64, k: usize| {
        let d = c.derivatives(u, k).unwrap();
        if k == 0 {
            d.point() - Point3::new(0.0, 0.0, 0.0)
        } else {
            d.get(k).unwrap()
        }
    };
    (1..32).any(|i| {
        let u = d.start() + d.length() * f64::from(i) / 32.0;
        (1..=max_order).any(|k| {
            let slope = (value(u + H, k - 1) - value(u - H, k - 1)) * (0.5 / H);
            (c.derivatives(u, k).unwrap().get(k).unwrap() - slope).length() > LIMIT
        })
    })
}

#[test]
fn the_spline_is_continuous_and_jumps_only_in_the_third_derivative() {
    let s = Spline::new(1.0, 1.0);
    let from = |side, k| s.derivatives_from(1.0, 3, side).unwrap().get(k).unwrap();
    for k in 1..=2 {
        assert_eq!(from(Side::Before, k), from(Side::After, k), "C^({k})");
    }
    assert_eq!(from(Side::Before, 3), Vector3::new(0.0, 1.0, 0.0));
    assert_eq!(from(Side::After, 3), Vector3::new(0.0, 13.0, 0.0));
    assert_eq!(s.breaks(), vec![1.0]);
}

#[test]
fn the_old_fixed_step_check_rejects_a_correct_spline_at_its_knot() {
    // The knot is a sample, and a central difference across it gives the
    // mean of the two third derivatives, 7, where the curve says 13.
    assert!(old_check_finds_fault(&Spline::new(1.0, 1.0), MAX_ORDER));
}

#[test]
fn a_correct_spline_passes_at_every_size() {
    for (size, param) in SIZES {
        let s = Spline::new(size, param);
        assert_eq!(
            curve_fault(&s, MAX_ORDER, 0.1 * size),
            None,
            "size {size}, parameter scale {param}"
        );
        check_curve(&s, MAX_ORDER, 0.1 * size);
    }
}

#[test]
fn smooth_pieces_are_split_at_the_breaks() {
    let s = Spline::new(1.0, 1.0);
    let pieces = curve_pieces(&s).unwrap();
    assert_eq!(
        pieces,
        vec![
            ParameterRange::new(0.0, 1.0).unwrap(),
            ParameterRange::new(1.0, 2.0).unwrap()
        ]
    );
}

#[test]
fn a_jump_the_shape_does_not_list_is_rejected_at_every_size() {
    // The limit scales with the shape, and must not grow to cover a knot.
    for (size, param) in SIZES {
        let s = Spline {
            lists_breaks: false,
            ..Spline::new(size, param)
        };
        assert!(
            curve_fault(&s, MAX_ORDER, 0.1 * size).is_some(),
            "size {size}, parameter scale {param}"
        );
    }
}

#[test]
fn a_wrong_derivative_is_rejected_at_every_size() {
    // Off by one part in a million. The old absolute limit of 1e-6 would
    // accept this on a shape under a millimetre.
    for (size, param) in SIZES {
        let s = Spline::new(size, param);
        for order in 1..=3 {
            let wrong = Wrong::scaled(&s, order, 1e-6);
            assert!(
                curve_fault(&wrong, MAX_ORDER, 0.1 * size).is_some(),
                "C^({order}), size {size}, parameter scale {param}"
            );
        }
    }
}

#[test]
fn the_old_check_was_blind_to_a_wrong_derivative_on_a_small_shape() {
    let s = Spline::new(1e-3, 1.0);
    let wrong = Wrong::scaled(&s, 1, 1e-4);
    assert!(!old_check_finds_fault(&wrong, 1));
    assert!(curve_fault(&wrong, MAX_ORDER, 0.1e-3).is_some());
}

#[test]
fn the_limit_is_far_below_a_one_in_a_million_error() {
    for (size, param) in SIZES {
        let s = Spline::new(size, param);
        for piece in curve_pieces(&s).unwrap() {
            for k in 1..=MAX_ORDER {
                for slope in curve_slopes(&s, k, piece).unwrap() {
                    assert!(
                        slope.limit < 1e-7 * slope.value.length().max(size / param.powi(k as i32)),
                        "C^({k}) at {}, size {size}, parameter scale {param}: {slope:?}",
                        slope.parameter
                    );
                }
            }
        }
    }
}

#[test]
fn an_error_just_over_the_limit_is_rejected_and_just_under_accepted() {
    for (size, param) in [(1.0, 1.0), (1e-3, 1.0), (1e4, 1.0), (1.0, 1e3)] {
        let s = Spline::new(size, param);
        let second = curve_pieces(&s).unwrap()[1];
        let slopes = curve_slopes(&s, 3, second).unwrap();
        let target = slopes[10];
        let at = |fraction: f64| {
            let wrong = Wrong::shifted(
                &s,
                3,
                Vector3::new(0.0, target.limit * fraction, 0.0),
                target.parameter,
            );
            curve_fault(&wrong, MAX_ORDER, 0.1 * size)
        };
        // The true derivative is itself off by a small part of the limit, so
        // the cases are not at the limit but either side of it.
        assert_eq!(at(0.0), None, "size {size}");
        assert_eq!(at(0.9), None, "size {size}");
        assert!(at(1.1).is_some(), "size {size}");
        assert!(at(100.0).is_some(), "size {size}");
    }
}

/// `(size x(u), size y(u), size v)` over `u`, `v` in `[0, 2 param]`: the
/// spline's `x` and `y` extruded along `z`.
struct Extrusion {
    spline: Spline,
}

impl Extrusion {
    fn at(
        &self,
        (u, v): (f64, f64),
        order: usize,
        after: bool,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.u_domain().check(u)?;
        self.v_domain().check(v)?;
        if order > MAX_ORDER {
            return Err(GeometryError::UnsupportedDerivativeOrder {
                requested: order,
                max: MAX_ORDER,
            });
        }
        let s = &self.spline;
        let along = |k: usize| {
            let d = s.derivative(u, k, after);
            Vector3::new(d.x, d.y, 0.0)
        };
        let p = along(0);
        SurfaceDerivatives::from_fn(
            Point3::new(p.x, p.y, s.size * v / s.param),
            order,
            |i, j| match (i, j) {
                (_, 0) => along(i),
                (0, 1) => Vector3::new(0.0, 0.0, s.size / s.param),
                _ => Vector3::ZERO,
            },
        )
    }
}

impl Surface for Extrusion {
    fn moved(
        &self,
        _: &geometry::RigidTransform,
    ) -> Result<std::sync::Arc<dyn geometry::Surface + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not moved in this test")
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn u_domain(&self) -> ParameterRange {
        self.spline.domain()
    }

    fn v_domain(&self) -> ParameterRange {
        self.spline.domain()
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        Ok(self.at((u, v), 0, u < self.u_domain().end())?.point())
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.at((u, v), order, u < self.u_domain().end())
    }

    fn derivatives_from(
        &self,
        u: f64,
        v: f64,
        order: usize,
        u_side: Side,
        v_side: Side,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        for (domain, parameter, side) in
            [(self.u_domain(), u, u_side), (self.v_domain(), v, v_side)]
        {
            domain.check(parameter)?;
            let leaves = match side {
                Side::After => parameter == domain.end(),
                Side::Before => parameter == domain.start(),
            };
            if leaves {
                return Err(GeometryError::SideOutOfDomain { parameter, side });
            }
        }
        self.at((u, v), order, u_side == Side::After)
    }

    fn u_breaks(&self) -> Vec<f64> {
        self.spline.breaks()
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        let d = self.derivatives(u, v, 1)?;
        d.get(1, 0)
            .unwrap()
            .cross(d.get(0, 1).unwrap())
            .normalized()
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        Ok(corner(self.spline.size))
    }
}

/// A surface with one partial made wrong, scaled by `1 + relative`.
struct WrongSurface<'a> {
    inner: &'a dyn Surface,
    partial: (usize, usize),
    relative: f64,
}

impl WrongSurface<'_> {
    fn change(&self, n: usize, d: SurfaceDerivatives) -> Result<SurfaceDerivatives, GeometryError> {
        SurfaceDerivatives::from_fn(d.point(), n, |i, j| {
            let v = d.get(i, j).unwrap();
            if (i, j) == self.partial {
                v * (1.0 + self.relative)
            } else {
                v
            }
        })
    }
}

impl Surface for WrongSurface<'_> {
    fn moved(
        &self,
        _: &geometry::RigidTransform,
    ) -> Result<std::sync::Arc<dyn geometry::Surface + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not moved in this test")
    }

    // It borrows, so it can't be `self`. No record, as for any unknown shape.
    fn as_any(&self) -> &dyn Any {
        &()
    }

    fn u_domain(&self) -> ParameterRange {
        self.inner.u_domain()
    }

    fn v_domain(&self) -> ParameterRange {
        self.inner.v_domain()
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.inner.evaluate(u, v)
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.change(order, self.inner.derivatives(u, v, order)?)
    }

    fn derivatives_from(
        &self,
        u: f64,
        v: f64,
        order: usize,
        u_side: Side,
        v_side: Side,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.change(
            order,
            self.inner.derivatives_from(u, v, order, u_side, v_side)?,
        )
    }

    fn u_breaks(&self) -> Vec<f64> {
        self.inner.u_breaks()
    }

    fn v_breaks(&self) -> Vec<f64> {
        self.inner.v_breaks()
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.inner.normal(u, v)
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.inner.bounding_box()
    }
}

/// A surface that lists a break in each direction, with its points just before
/// one of them moved by `gap`.
struct Torn<'a> {
    inner: &'a Extrusion,
    in_v: bool,
    gap: f64,
}

impl Surface for Torn<'_> {
    fn moved(
        &self,
        _: &geometry::RigidTransform,
    ) -> Result<std::sync::Arc<dyn geometry::Surface + Send + Sync>, geometry::GeometryError> {
        unimplemented!("not moved in this test")
    }

    // It borrows, so it can't be `self`. No record, as for any unknown shape.
    fn as_any(&self) -> &dyn Any {
        &()
    }

    fn u_domain(&self) -> ParameterRange {
        self.inner.u_domain()
    }

    fn v_domain(&self) -> ParameterRange {
        self.inner.v_domain()
    }

    fn evaluate(&self, u: f64, v: f64) -> Result<Point3, GeometryError> {
        self.inner.evaluate(u, v)
    }

    fn derivatives(
        &self,
        u: f64,
        v: f64,
        order: usize,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        self.inner.derivatives(u, v, order)
    }

    fn derivatives_from(
        &self,
        u: f64,
        v: f64,
        order: usize,
        u_side: Side,
        v_side: Side,
    ) -> Result<SurfaceDerivatives, GeometryError> {
        let d = self.inner.derivatives_from(u, v, order, u_side, v_side)?;
        let (t, side) = if self.in_v { (v, v_side) } else { (u, u_side) };
        let torn = t == self.inner.spline.param && side == Side::Before;
        let gap = Vector3::new(0.0, 0.0, if torn { self.gap } else { 0.0 });
        SurfaceDerivatives::from_fn(d.point() + gap, order, |i, j| d.get(i, j).unwrap())
    }

    fn u_breaks(&self) -> Vec<f64> {
        vec![self.inner.spline.param]
    }

    fn v_breaks(&self) -> Vec<f64> {
        vec![self.inner.spline.param]
    }

    fn normal(&self, u: f64, v: f64) -> Result<Vector3, GeometryError> {
        self.inner.normal(u, v)
    }

    fn bounding_box(&self) -> Result<BoundingBox, GeometryError> {
        self.inner.bounding_box()
    }
}

const SURFACE_SIZES: [(f64, f64); 4] = [(1.0, 1.0), (1e-3, 1.0), (1e4, 1.0), (1.0, 1e-3)];

#[test]
fn a_correct_spline_surface_passes_at_every_size() {
    for (size, param) in SURFACE_SIZES {
        let s = Extrusion {
            spline: Spline::new(size, param),
        };
        assert_eq!(
            surface_fault(&s, 3, 0.1 * size),
            None,
            "size {size}, parameter scale {param}"
        );
        check_surface(&s, 3, 0.1 * size);
    }
}

#[test]
fn a_surface_jump_the_shape_does_not_list_is_rejected() {
    for (size, param) in SURFACE_SIZES {
        let s = Extrusion {
            spline: Spline {
                lists_breaks: false,
                ..Spline::new(size, param)
            },
        };
        assert!(surface_fault(&s, 3, 0.1 * size).is_some(), "size {size}");
    }
}

#[test]
fn a_wrong_partial_is_rejected_in_each_direction_at_every_size() {
    for (size, param) in SURFACE_SIZES {
        let s = Extrusion {
            spline: Spline::new(size, param),
        };
        for partial in [(1, 0), (0, 1), (2, 0), (3, 0)] {
            let wrong = WrongSurface {
                inner: &s,
                partial,
                relative: 1e-6,
            };
            assert!(
                surface_fault(&wrong, 3, 0.1 * size).is_some(),
                "partial {partial:?}, size {size}, parameter scale {param}"
            );
        }
    }
}

#[test]
fn a_gap_just_before_a_break_is_rejected_in_each_direction() {
    for (size, param) in SURFACE_SIZES {
        let inner = &Extrusion {
            spline: Spline::new(size, param),
        };
        for in_v in [false, true] {
            let fault = |gap| surface_fault(&Torn { inner, in_v, gap }, 3, 0.1 * size);
            assert_eq!(fault(0.0), None, "size {size}, in v: {in_v}");
            assert!(fault(1e-6 * size).is_some(), "size {size}, in v: {in_v}");
        }
    }
}
