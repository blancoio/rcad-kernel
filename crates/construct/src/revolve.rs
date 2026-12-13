use crate::{CollapsedSides, ConstructError, Revolution, RevolutionMap, RevolvedSurface};
use geometry::{Circle, Frame, GeometryError, ParameterRange, Point3, Vector3};
use numeric::Tolerance;
use nurbs::{AngleMap, KnotVector, NurbsCurve, NurbsError, NurbsSurface};
use std::f64::consts::TAU;

/// The axis: a point on it and its unit direction.
struct Axis {
    origin: Point3,
    z: Vector3,
}

/// The axis, checked: direction first, then origin.
fn check_axis(origin: Point3, direction: Vector3) -> Result<Axis, ConstructError> {
    let z = direction.normalized()?;
    if !origin.is_finite() {
        return Err(GeometryError::NonFinitePoint.into());
    }
    Ok(Axis { origin, z })
}

/// The angle, checked: positive and finite, then at most a full turn.
fn check_angle(angle: f64) -> Result<ParameterRange, ConstructError> {
    // NaN fails both tests of the first.
    if !angle.is_finite() || angle <= 0.0 {
        return Err(ConstructError::InvalidAngle { angle });
    }
    let turn = ParameterRange::new(0.0, angle)?;
    if angle > TAU {
        return Err(GeometryError::ExceedsFullTurn { domain: turn }.into());
    }
    Ok(turn)
}

/// A point of the profile seen from the axis: the foot of its perpendicular
/// on the axis, the radial vector from the foot, and its length.
#[derive(Clone, Copy)]
struct Radial {
    foot: Point3,
    arm: Vector3,
    radius: f64,
}

impl Radial {
    fn new(point: Point3, axis: &Axis) -> Result<Self, ConstructError> {
        let height = (point - axis.origin).dot(axis.z);
        let foot = axis.origin + axis.z * height;
        let arm = point - foot;
        let radius = arm.length();
        if !(foot.is_finite() && radius.is_finite()) {
            return Err(NurbsError::Overflow.into());
        }
        Ok(Self { foot, arm, radius })
    }
}

/// What the checks on the profile's control points found out.
struct Profile {
    radials: Vec<Radial>,
    /// The signed distance of each control point from the axis along `x`.
    rho: Vec<f64>,
    /// The largest distance of a control point from the axis.
    r_max: f64,
}

impl Profile {
    /// Checks the control points `points`, in this order: not all on the axis
    /// ([`ConstructError::ProfileOnAxis`]), all in the plane through the axis
    /// and the farthest of them ([`ConstructError::ProfileNotInAxisPlane`]).
    fn new(points: &[Point3], axis: &Axis, tolerance: Tolerance) -> Result<Self, ConstructError> {
        let radials = points
            .iter()
            .map(|&p| Radial::new(p, axis))
            .collect::<Result<Vec<_>, _>>()?;
        if radials.iter().all(|r| tolerance.is_zero(r.radius)) {
            return Err(ConstructError::ProfileOnAxis);
        }
        // The first one on a tie.
        let mut far = radials[0];
        for r in &radials[1..] {
            if r.radius > far.radius {
                far = *r;
            }
        }
        let x = far.arm.normalized()?;
        let y = axis.z.cross(x);
        if radials.iter().any(|r| !tolerance.is_zero(r.arm.dot(y))) {
            return Err(ConstructError::ProfileNotInAxisPlane);
        }
        let rho = radials.iter().map(|r| r.arm.dot(x)).collect();
        Ok(Self {
            r_max: far.radius,
            radials,
            rho,
        })
    }

    /// [`ConstructError::ProfileCrossesAxis`] if a signed distance reaches
    /// minus the linear tolerance (`<=`).
    fn check_crossing(&self, tolerance: Tolerance) -> Result<(), ConstructError> {
        check_least(
            self.rho.iter().copied().fold(f64::INFINITY, f64::min),
            tolerance,
        )
    }

    /// `Geometry(ExtentBelowTolerance)` if the farthest control point sweeps
    /// less than the linear tolerance.
    fn check_extent(&self, angle: f64, tolerance: Tolerance) -> Result<(), ConstructError> {
        let extent = self.r_max * angle;
        if tolerance.is_zero(extent) {
            return Err(GeometryError::ExtentBelowTolerance { extent }.into());
        }
        Ok(())
    }
}

/// [`ConstructError::ProfileCrossesAxis`] if the least signed distance from
/// the axis is at most minus the linear tolerance.
fn check_least(least: f64, tolerance: Tolerance) -> Result<(), ConstructError> {
    if least <= -tolerance.linear() {
        return Err(ConstructError::ProfileCrossesAxis);
    }
    Ok(())
}

/// The spline of a unit circle turned from 0 to `angle`, with the map from the
/// turn's angle to its parameter.
struct Turn {
    spline: NurbsCurve,
    angles: AngleMap,
    /// The circle's radius: a power of two, so that dividing by it is exact.
    radius: f64,
}

impl Turn {
    fn new(turn: ParameterRange, tolerance: Tolerance) -> Result<Self, ConstructError> {
        let frame = Frame::new(
            Point3::new(0.0, 0.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
            Vector3::new(1.0, 0.0, 0.0),
            tolerance,
        )?;
        // The knots and weights depend on the domain only. A circle refuses a
        // sweep under the linear tolerance, so for a short turn of a profile far
        // from the axis it is made larger, by doubling.
        let mut radius = 1.0;
        let circle = loop {
            match Circle::new(frame, radius, turn, tolerance) {
                Err(GeometryError::ExtentBelowTolerance { .. }) if radius < 1e300 => radius *= 2.0,
                other => break other?,
            }
        };
        Ok(Self {
            spline: NurbsCurve::from_circle(&circle)?,
            angles: AngleMap::from_circle(&circle),
            radius,
        })
    }
}

/// The surface whose rows are the profile turned: `u` is the turn spline's
/// parameter, `v` the profile's.
///
/// The net is `Q_ij = foot_j + cx_i a_j + cy_i (z x a_j)` with weight
/// `wc_i * w_j`, where `(cx_i, cy_i)` is the turn spline's unit control point
/// `i`, and `foot_j`, `a_j` are those of the profile's control point `j`. Row 0
/// is the profile's, bit for bit.
fn spline_core(
    knots: &KnotVector,
    points: &[Point3],
    weights: &[f64],
    profile: &Profile,
    axis: &Axis,
    turn: ParameterRange,
    tolerance: Tolerance,
) -> Result<Revolution, ConstructError> {
    let rim = Turn::new(turn, tolerance)?;
    let rows = rim.spline.control_points().len();
    let mut net = Vec::with_capacity(rows * points.len());
    let mut net_weights = Vec::with_capacity(net.capacity());
    for (i, (c, &wc)) in rim
        .spline
        .control_points()
        .iter()
        .zip(rim.spline.weights())
        .enumerate()
    {
        let (cx, cy) = (c.x / rim.radius, c.y / rim.radius);
        for ((&p, &w), r) in points.iter().zip(weights).zip(&profile.radials) {
            let q = if i == 0 {
                p
            } else {
                r.foot + r.arm * cx + axis.z.cross(r.arm) * cy
            };
            // A control point whose distance from the axis is more than an `f64`
            // holds, as a corner of a quarter turn of a profile near the limit
            // is, is refused although its coordinates fit: nothing could take
            // its radius.
            if !q.is_finite() || !(q - r.foot).length().is_finite() {
                return Err(NurbsError::Overflow.into());
            }
            net.push(q);
            net_weights.push(wc * w);
        }
    }
    let surface = NurbsSurface::new(rim.spline.knots().clone(), knots.clone(), net, net_weights)?;
    let (first, last) = (profile.radials[0], profile.radials[points.len() - 1]);
    Ok(Revolution {
        surface: RevolvedSurface::Spline(surface),
        map: RevolutionMap::spline(turn, rim.angles),
        collapsed: CollapsedSides {
            v_start: tolerance.is_zero(first.radius),
            v_end: tolerance.is_zero(last.radius),
        },
        deviation: 0.0,
    })
}

/// Turns `curve` by `angle` radians about the line through `axis_origin` along
/// `axis_direction`, whose own length is ignored, and gives the spline surface
/// it sweeps.
///
/// The turn is counter-clockwise about the direction (right hand), from the
/// profile at angle 0 to `angle`. A clockwise turn is a turn about the reversed
/// direction. `u` goes round the axis and `v` along the profile: `v` is the
/// curve's own parameter and `u` the parameter of the spline
/// [`NurbsCurve::from_circle`] makes of a circle over `[0, angle]`, whose knots
/// and weights the surface takes, so `u` is not the angle (see
/// [`nurbs::AngleMap`]). The net is each control point of the curve turned
/// along that spline's control polygon, and its row at `u = 0` is the curve's
/// control points, bit for bit. A turn of a full circle closes to rounding, not
/// bit for bit.
///
/// A control point out of the profile's plane by under the linear tolerance is
/// revolved as it stands: nothing is projected. A side is collapsed when its end
/// of the curve is less than the linear tolerance from the axis; the net is not
/// moved onto the axis.
///
/// # Errors
///
/// In this order: `Geometry(InvalidDirection)` for an axis direction that is
/// zero or not finite; `Geometry(NonFinitePoint)` for an origin that is not
/// finite; [`ConstructError::InvalidAngle`] for an angle that is NaN, infinite,
/// zero or negative; `Geometry(ExceedsFullTurn)` for an angle over a full turn
/// (a full turn is accepted); [`ConstructError::ProfileOnAxis`] if every control
/// point is less than the linear tolerance from the axis;
/// [`ConstructError::ProfileNotInAxisPlane`] if a control point is at least the
/// linear tolerance out of the plane through the axis and the control point
/// farthest from it; [`ConstructError::ProfileCrossesAxis`] if a control point
/// is on the far side of the axis, at least the linear tolerance past it
/// (a curve that stays on one side with a control polygon that does not is
/// refused: the test is on the control points); `Geometry(ExtentBelowTolerance)`
/// if the farthest control point's sweep is under the linear tolerance; then
/// whatever building refuses, such as `Nurbs(Overflow)` for a profile so far out
/// that a corner of the turn does not fit in an `f64`.
pub fn revolve_spline(
    curve: &NurbsCurve,
    axis_origin: Point3,
    axis_direction: Vector3,
    angle: f64,
    tolerance: Tolerance,
) -> Result<Revolution, ConstructError> {
    let axis = check_axis(axis_origin, axis_direction)?;
    let turn = check_angle(angle)?;
    let profile = Profile::new(curve.control_points(), &axis, tolerance)?;
    profile.check_crossing(tolerance)?;
    profile.check_extent(angle, tolerance)?;
    spline_core(
        curve.knots(),
        curve.control_points(),
        curve.weights(),
        &profile,
        &axis,
        turn,
        tolerance,
    )
}
