//! Planar profiles: one outer loop and any number of holes, each a closed ring
//! of curves in one plane, with every curve's p-curve on that plane.

use crate::ConstructError;
use geometry::{
    Circle, Circle2, Curve, Curve2, Frame, GeometryError, Line, Line2, ParameterRange, Point2,
    Point3, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use nurbs::{NurbsCurve, NurbsCurve2, NurbsError};
use std::f64::consts::{PI, TAU};
use std::fmt;

/// How far a curve may be out of the profile's plane, as a fraction of the
/// linear tolerance: a control point is accepted when its distance from the
/// plane is strictly under `PLANARITY_FRACTION * tolerance.linear()`. A
/// distance equal to the limit is refused.
///
/// A tenth, not the whole tolerance: the p-curve, the extrusion and the
/// booleans each add error of their own, and the edge must still be within
/// tolerance at the end. If imported flat faces are refused, this is the
/// number to raise.
pub const PLANARITY_FRACTION: f64 = 0.1;

/// A curve as the caller gives it, by type. Nothing is recognised: a spline
/// that happens to be straight or circular stays a spline.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileCurve {
    /// A line segment.
    Line(Line),
    /// A circle, or an arc of one.
    Circle(Circle),
    /// A spline.
    Spline(NurbsCurve),
}

/// Which loop of a profile: the outer one, or the hole at this position in the
/// caller's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopIndex {
    /// The outer loop.
    Outer,
    /// The hole at this position, from 0.
    Hole(usize),
}

impl fmt::Display for LoopIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outer => write!(f, "outer loop"),
            Self::Hole(index) => write!(f, "hole {index}"),
        }
    }
}

/// A curve of a profile with its p-curve on the profile's plane. Both have the
/// same parameter and domain.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileEdge {
    /// A line and its p-curve.
    Line { curve: Line, pcurve: Line2 },
    /// A circle and its p-curve.
    Circle { curve: Circle, pcurve: Circle2 },
    /// A spline and its p-curve: the control points in the plane's axes, with
    /// the same knots and weights.
    Spline {
        curve: NurbsCurve,
        pcurve: NurbsCurve2,
    },
}

impl ProfileEdge {
    /// The curve in model space.
    pub fn curve(&self) -> &dyn Curve {
        match self {
            Self::Line { curve, .. } => curve,
            Self::Circle { curve, .. } => curve,
            Self::Spline { curve, .. } => curve,
        }
    }

    /// The curve's p-curve on the profile's plane, in the frame's `(x, y)`.
    pub fn pcurve(&self) -> &dyn Curve2 {
        match self {
            Self::Line { pcurve, .. } => pcurve,
            Self::Circle { pcurve, .. } => pcurve,
            Self::Spline { pcurve, .. } => pcurve,
        }
    }
}

/// One closed ring of a profile.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileLoop {
    edges: Vec<ProfileEdge>,
    sources: Vec<usize>,
    area: f64,
    reversed: bool,
}

impl ProfileLoop {
    /// The edges in order. Each ends where the next starts, the last at the
    /// first, to within the linear tolerance.
    pub fn edges(&self) -> &[ProfileEdge] {
        &self.edges
    }

    /// For each edge, the index of the caller's curve it was cut from. A
    /// spline with creases gives several edges with the same source.
    ///
    /// After a reversal the sources run downwards: the last curve of the
    /// caller's loop is the first edge.
    pub fn sources(&self) -> &[usize] {
        &self.sources
    }

    /// The signed area the loop encloses, seen from the profile's normal:
    /// positive for the outer loop, negative for a hole.
    pub fn area(&self) -> f64 {
        self.area
    }

    /// Whether the caller's loop ran the wrong way round and was reversed: the
    /// outer loop clockwise, or a hole counterclockwise.
    pub fn reversed(&self) -> bool {
        self.reversed
    }
}

/// An outer loop and any number of holes, in one plane.
///
/// The plane is found from the outer loop. Its normal is that of Newell's
/// vector of the control polygon, signed so that the component of largest
/// magnitude is positive, and its origin is the mean of the polygon's
/// vertices. Every control point of every loop must be strictly within
/// [`PLANARITY_FRACTION`] of the linear tolerance of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    frame: Frame,
    outer: ProfileLoop,
    holes: Vec<ProfileLoop>,
}

/// A curve of the caller's, or a piece of one cut at a crease.
struct Piece {
    curve: ProfileCurve,
    source: usize,
}

type Rings = Vec<(LoopIndex, Vec<Piece>)>;

impl Profile {
    /// Builds a profile from the caller's loops.
    ///
    /// Each loop is a ring of curves in order, each ending where the next
    /// starts. Splines are cut at their creases (`crease_angle` or more
    /// between the two sides of a break; usually `tolerance.angular()`).
    /// Curves are otherwise kept as they are: nothing is snapped, merged or
    /// recognised.
    ///
    /// Fails, one stage at a time over every loop (the outer loop, then the
    /// holes in order, then the lowest curve first):
    /// 1. [`ConstructError::InvalidCreaseAngle`] unless
    ///    `0 < crease_angle <= pi`;
    /// 2. [`ConstructError::EmptyLoop`];
    /// 3. [`ConstructError::Gap`]: the end of a curve is not strictly under
    ///    the linear tolerance from the start of the next;
    /// 4. [`ConstructError::Crease`];
    /// 5. [`ConstructError::NoPlane`], or what the frame refuses;
    /// 6. [`ConstructError::NotPlanar`], or `Geometry(Overflow)`;
    /// 7. what a p-curve refuses, which is not expected after the last stage;
    /// 8. [`ConstructError::AreaTooSmall`]: the loop's area is under its
    ///    perimeter times the linear tolerance (`|area| < perimeter * linear`
    ///    is refused; equal is accepted);
    /// 9. what reversing a loop refuses.
    ///
    /// The outer loop must run counterclockwise seen from the plane's normal
    /// and each hole clockwise. A loop that does not is reversed: its edges
    /// and sources in the opposite order, each curve run the other way and the
    /// p-curves made again. A line keeps its origin, with the direction
    /// negated, and an analytic curve takes the negated domain, so its point at
    /// `-t` is the original's at `t`. One exception: a circle on `[s, e]`
    /// whose negated span `[-e, -s]` is a rounding longer than a full turn
    /// ends at `-e + TAU` instead, a rounding short of `-s`, because
    /// [`Circle::new`] refuses `end > start + TAU`. There `-s` is outside the
    /// domain, and the point at the end is the original's at `s` within the
    /// linear tolerance. A spline is reversed as [`NurbsCurve::reversed`] does,
    /// on the same domain.
    pub fn new(
        outer: Vec<ProfileCurve>,
        holes: Vec<Vec<ProfileCurve>>,
        crease_angle: f64,
        tolerance: Tolerance,
    ) -> Result<Self, ConstructError> {
        if !(crease_angle > 0.0 && crease_angle <= PI) {
            return Err(ConstructError::InvalidCreaseAngle {
                angle: crease_angle,
            });
        }
        let mut input: Vec<(LoopIndex, Vec<ProfileCurve>)> = vec![(LoopIndex::Outer, outer)];
        input.extend(
            holes
                .into_iter()
                .enumerate()
                .map(|(k, hole)| (LoopIndex::Hole(k), hole)),
        );

        for (which, curves) in &input {
            if curves.is_empty() {
                return Err(ConstructError::EmptyLoop { which: *which });
            }
        }
        for (which, curves) in &input {
            check_closed(*which, curves, tolerance)?;
        }
        let mut rings: Rings = Vec::with_capacity(input.len());
        for (which, curves) in input {
            rings.push((
                which,
                cut_at_creases(which, curves, crease_angle, tolerance)?,
            ));
        }

        let frame = find_frame(&rings, tolerance)?;
        for (which, pieces) in &rings {
            check_planar(*which, pieces, &frame, tolerance)?;
        }

        let mut loops = Vec::with_capacity(rings.len());
        for (which, pieces) in rings {
            loops.push((which, make_loop(pieces, &frame)?));
        }
        for (which, ring) in &mut loops {
            let (area, perimeter) = measure(&ring.edges)?;
            // Kept as `>=` and negated, so that a NaN is refused too.
            let big_enough = area.abs() >= perimeter * tolerance.linear();
            if !big_enough {
                return Err(ConstructError::AreaTooSmall {
                    which: *which,
                    area,
                    perimeter,
                });
            }
            ring.area = area;
        }
        let mut oriented = Vec::with_capacity(loops.len());
        for (which, ring) in loops {
            let wanted_positive = which == LoopIndex::Outer;
            oriented.push(if (ring.area > 0.0) == wanted_positive {
                ring
            } else {
                reverse_loop(ring, &frame, tolerance)?
            });
        }
        let mut oriented = oriented.into_iter();
        // The outer loop is first, and the list was never empty.
        let outer = oriented.next().ok_or(ConstructError::NoPlane)?;
        Ok(Self {
            frame,
            outer,
            holes: oriented.collect(),
        })
    }

    /// The profile's plane: the origin, the normal as `z` and two axes in it.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// The outer loop.
    pub fn outer(&self) -> &ProfileLoop {
        &self.outer
    }

    /// The holes, in the caller's order.
    pub fn holes(&self) -> &[ProfileLoop] {
        &self.holes
    }

    /// The area of the profile: the outer loop's, less each hole's. Positive.
    pub fn area(&self) -> f64 {
        self.holes
            .iter()
            .fold(self.outer.area, |sum, hole| sum + hole.area)
    }
}

/// The two ends of a curve.
fn end_points(curve: &ProfileCurve) -> Result<(Point3, Point3), ConstructError> {
    match curve {
        ProfileCurve::Line(line) => {
            let d = line.domain();
            Ok((line.evaluate(d.start())?, line.evaluate(d.end())?))
        }
        ProfileCurve::Circle(circle) => {
            let d = circle.domain();
            Ok((circle.evaluate(d.start())?, circle.evaluate(d.end())?))
        }
        ProfileCurve::Spline(spline) => match spline.control_points() {
            [first, .., last] => Ok((*first, *last)),
            points => Err(NurbsError::ControlPointCountMismatch {
                expected: 2,
                found: points.len(),
            }
            .into()),
        },
    }
}

/// Each curve ends where the next starts, the last at the first.
fn check_closed(
    which: LoopIndex,
    curves: &[ProfileCurve],
    tolerance: Tolerance,
) -> Result<(), ConstructError> {
    for (index, curve) in curves.iter().enumerate() {
        let (_, end) = end_points(curve)?;
        let next = &curves[(index + 1) % curves.len()];
        let (start, _) = end_points(next)?;
        if !end.coincides_with(start, tolerance) {
            return Err(ConstructError::Gap {
                which,
                index,
                distance: (start - end).length(),
            });
        }
    }
    Ok(())
}

/// The curves as pieces: each spline cut at its creases.
fn cut_at_creases(
    which: LoopIndex,
    curves: Vec<ProfileCurve>,
    crease_angle: f64,
    tolerance: Tolerance,
) -> Result<Vec<Piece>, ConstructError> {
    let mut pieces = Vec::with_capacity(curves.len());
    for (source, curve) in curves.into_iter().enumerate() {
        match curve {
            ProfileCurve::Spline(spline) => {
                let cut = spline
                    .split_at_creases(crease_angle, tolerance)
                    .map_err(|error| ConstructError::Crease {
                        which,
                        index: source,
                        error,
                    })?;
                pieces.extend(cut.into_iter().map(|piece| Piece {
                    curve: ProfileCurve::Spline(piece),
                    source,
                }));
            }
            other => pieces.push(Piece {
                curve: other,
                source,
            }),
        }
    }
    Ok(pieces)
}

/// The control points of a curve, in order: a line's two ends, the control
/// points of a circle as a spline, a spline's own. They hold the curve between
/// them.
fn control_points(curve: &ProfileCurve) -> Result<Vec<Point3>, ConstructError> {
    match curve {
        ProfileCurve::Line(_) => {
            let (start, end) = end_points(curve)?;
            Ok(vec![start, end])
        }
        ProfileCurve::Circle(circle) => {
            Ok(NurbsCurve::from_circle(circle)?.control_points().to_vec())
        }
        ProfileCurve::Spline(spline) => Ok(spline.control_points().to_vec()),
    }
}

/// The plane of the outer loop: Newell's vector of its control polygon for the
/// normal, the mean of the polygon's vertices for the origin.
fn find_frame(rings: &Rings, tolerance: Tolerance) -> Result<Frame, ConstructError> {
    let mut polygon: Vec<Point3> = Vec::new();
    if let Some((_, pieces)) = rings.first() {
        for piece in pieces {
            let points = control_points(&piece.curve)?;
            // Each curve's last point is the next curve's first.
            polygon.extend(points.iter().copied().take(points.len().saturating_sub(1)));
        }
    }
    let mut newell = [0.0; 3];
    let mut sum = [0.0; 3];
    for (i, &p) in polygon.iter().enumerate() {
        let q = polygon[(i + 1) % polygon.len()];
        newell[0] += (p.y - q.y) * (p.z + q.z);
        newell[1] += (p.z - q.z) * (p.x + q.x);
        newell[2] += (p.x - q.x) * (p.y + q.y);
        sum[0] += p.x;
        sum[1] += p.y;
        sum[2] += p.z;
    }
    let normal = Vector3::new(newell[0], newell[1], newell[2])
        .normalized()
        .map_err(|_| ConstructError::NoPlane)?;

    let components = [normal.x, normal.y, normal.z];
    let (mut largest, mut smallest) = (0, 0);
    for i in 1..3 {
        if components[i].abs() > components[largest].abs() {
            largest = i;
        }
        if components[i].abs() < components[smallest].abs() {
            smallest = i;
        }
    }
    let normal = if components[largest] < 0.0 {
        normal * -1.0
    } else {
        normal
    };
    let mut hint = [0.0; 3];
    hint[smallest] = 1.0;
    let n = polygon.len() as f64;
    let origin = Point3::new(sum[0] / n, sum[1] / n, sum[2] / n);
    Ok(Frame::new(
        origin,
        normal,
        Vector3::new(hint[0], hint[1], hint[2]),
        tolerance,
    )?)
}

/// Every control point of every piece is strictly under the limit from the
/// plane.
fn check_planar(
    which: LoopIndex,
    pieces: &[Piece],
    frame: &Frame,
    tolerance: Tolerance,
) -> Result<(), ConstructError> {
    let limit = PLANARITY_FRACTION * tolerance.linear();
    for piece in pieces {
        for point in control_points(&piece.curve)? {
            let distance = (point - frame.origin()).dot(frame.z_axis()).abs();
            if !distance.is_finite() {
                return Err(GeometryError::Overflow.into());
            }
            if distance >= limit {
                return Err(ConstructError::NotPlanar {
                    which,
                    index: piece.source,
                    distance,
                });
            }
        }
    }
    Ok(())
}

/// The point's coordinates in the frame's x and y axes.
fn project(point: Point3, frame: &Frame) -> Result<Point2, GeometryError> {
    let arm = point - frame.origin();
    let projected = Point2::new(arm.dot(frame.x_axis()), arm.dot(frame.y_axis()));
    if projected.u.is_finite() && projected.v.is_finite() {
        Ok(projected)
    } else {
        Err(GeometryError::Overflow)
    }
}

/// The direction's components along the frame's x and y axes.
fn project_vector(vector: Vector3, frame: &Frame) -> Vector2 {
    Vector2::new(vector.dot(frame.x_axis()), vector.dot(frame.y_axis()))
}

fn make_edge(curve: ProfileCurve, frame: &Frame) -> Result<ProfileEdge, ConstructError> {
    match curve {
        ProfileCurve::Line(line) => {
            let pcurve = Line2::new(
                project(line.origin(), frame)?,
                project_vector(line.direction(), frame),
                line.domain(),
            )?;
            Ok(ProfileEdge::Line {
                curve: line,
                pcurve,
            })
        }
        ProfileCurve::Circle(circle) => {
            let axes = circle.frame();
            let start = project_vector(axes.x_axis(), frame).normalized()? * circle.radius();
            let winding = if axes.z_axis().dot(frame.z_axis()) > 0.0 {
                Winding::CounterClockwise
            } else {
                Winding::Clockwise
            };
            let pcurve = Circle2::new(
                project(axes.origin(), frame)?,
                start,
                winding,
                circle.domain(),
            )?;
            Ok(ProfileEdge::Circle {
                curve: circle,
                pcurve,
            })
        }
        ProfileCurve::Spline(spline) => {
            let points = spline
                .control_points()
                .iter()
                .map(|&p| project(p, frame))
                .collect::<Result<Vec<_>, _>>()?;
            let pcurve =
                NurbsCurve2::new(spline.knots().clone(), points, spline.weights().to_vec())?;
            Ok(ProfileEdge::Spline {
                curve: spline,
                pcurve,
            })
        }
    }
}

fn make_loop(pieces: Vec<Piece>, frame: &Frame) -> Result<ProfileLoop, ConstructError> {
    let mut edges = Vec::with_capacity(pieces.len());
    let mut sources = Vec::with_capacity(pieces.len());
    for piece in pieces {
        sources.push(piece.source);
        edges.push(make_edge(piece.curve, frame)?);
    }
    Ok(ProfileLoop {
        edges,
        sources,
        area: 0.0,
        reversed: false,
    })
}

/// The signed area and the perimeter of a loop, from its p-curves.
fn measure(edges: &[ProfileEdge]) -> Result<(f64, f64), ConstructError> {
    let (mut area, mut perimeter) = (0.0, 0.0);
    for edge in edges {
        let (a, p) = match edge {
            ProfileEdge::Line { pcurve, .. } => measure_line(pcurve)?,
            ProfileEdge::Circle { pcurve, .. } => measure_circle(pcurve)?,
            ProfileEdge::Spline { pcurve, .. } => measure_spline(pcurve)?,
        };
        area += a;
        perimeter += p;
    }
    Ok((area, perimeter))
}

/// `1/2 (u0 v1 - v0 u1)` of the end points: half the integral of
/// `u dv - v du` along the segment.
fn measure_line(line: &Line2) -> Result<(f64, f64), GeometryError> {
    let d = line.domain();
    let (a, b) = (line.evaluate(d.start())?, line.evaluate(d.end())?);
    Ok((
        0.5 * (a.u * b.v - a.v * b.u),
        line.velocity().length() * d.length(),
    ))
}

/// With the centre `c` and the radius vector `w(t)` about it, the integral of
/// `p x p'` is `c x (w(b) - w(a))` plus `s R^2 (b - a)`, where `s` is 1 for a
/// counterclockwise circle and -1 for a clockwise one. Half of it is the area.
fn measure_circle(circle: &Circle2) -> Result<(f64, f64), GeometryError> {
    let d = circle.domain();
    let (a, b) = (circle.evaluate(d.start())?, circle.evaluate(d.end())?);
    let c = circle.centre();
    let start = circle.start();
    let sweep = match circle.winding() {
        Winding::CounterClockwise => d.length(),
        Winding::Clockwise => -d.length(),
    };
    let chord = (b.u - a.u, b.v - a.v);
    let area = 0.5 * (c.u * chord.1 - c.v * chord.0)
        + 0.5 * (start.u * start.u + start.v * start.v) * sweep;
    Ok((area, start.length() * d.length()))
}

/// Gauss-Legendre over each knot span, with at least 16 points and at least
/// the curve's degree. A span of a polynomial curve is integrated exactly (the
/// integrand `u v' - v u'` has degree `2 degree - 1`); a rational one to the
/// accuracy of a smooth integrand.
fn measure_spline(curve: &NurbsCurve2) -> Result<(f64, f64), GeometryError> {
    let rule = gauss_legendre(curve.degree().max(16));
    let domain = curve.domain();
    let mut knots: Vec<f64> = curve
        .knots()
        .as_slice()
        .iter()
        .copied()
        .filter(|&k| k >= domain.start() && k <= domain.end())
        .collect();
    knots.dedup();
    let (mut area, mut perimeter) = (0.0, 0.0);
    for span in knots.windows(2) {
        let (mid, half) = (0.5 * (span[0] + span[1]), 0.5 * (span[1] - span[0]));
        for &(x, weight) in &rule {
            let derivatives = curve.derivatives(mid + half * x, 1)?;
            let (p, velocity) = match derivatives.get(1) {
                Some(velocity) => (derivatives.point(), velocity),
                None => return Err(GeometryError::Overflow),
            };
            area += 0.5 * half * weight * (p.u * velocity.v - p.v * velocity.u);
            perimeter += half * weight * velocity.length();
        }
    }
    Ok((area, perimeter))
}

/// The `n` nodes and weights of Gauss-Legendre on `[-1, 1]`: each node a root
/// of the Legendre polynomial, found by Newton from the usual cosine guess.
pub(crate) fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    // The polynomial of degree `n` at `x`, and its derivative.
    let legendre = |x: f64| {
        let (mut before, mut value) = (1.0, x);
        for k in 2..=n {
            let k = k as f64;
            (before, value) = (
                value,
                ((2.0 * k - 1.0) * x * value - (k - 1.0) * before) / k,
            );
        }
        (value, n as f64 * (x * value - before) / (x * x - 1.0))
    };
    (0..n)
        .map(|i| {
            let mut x = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            for _ in 0..100 {
                let (value, slope) = legendre(x);
                let step = value / slope;
                x -= step;
                if step.abs() < 1e-16 {
                    break;
                }
            }
            let (_, slope) = legendre(x);
            (x, 2.0 / ((1.0 - x * x) * slope * slope))
        })
        .collect()
}

fn into_curve(edge: ProfileEdge) -> ProfileCurve {
    match edge {
        ProfileEdge::Line { curve, .. } => ProfileCurve::Line(curve),
        ProfileEdge::Circle { curve, .. } => ProfileCurve::Circle(curve),
        ProfileEdge::Spline { curve, .. } => ProfileCurve::Spline(curve),
    }
}

/// The curve run the other way. An analytic curve keeps its place and takes the
/// negated domain, so that its point at `-t` is the original's at `t`; a full
/// turn whose negated domain is a rounding too long ends at `start + TAU`.
fn reverse_curve(
    curve: ProfileCurve,
    tolerance: Tolerance,
) -> Result<ProfileCurve, ConstructError> {
    Ok(match curve {
        ProfileCurve::Line(line) => {
            let d = line.domain();
            ProfileCurve::Line(Line::new(
                line.origin(),
                line.direction() * -1.0,
                ParameterRange::new(-d.end(), -d.start())?,
                tolerance,
            )?)
        }
        ProfileCurve::Circle(circle) => {
            let d = circle.domain();
            let axes = circle.frame();
            let frame = Frame::new(
                axes.origin(),
                axes.z_axis() * -1.0,
                axes.x_axis(),
                tolerance,
            )?;
            let start = -d.end();
            // A domain of a full turn, rounded up when it was made, can come
            // out a rounding longer than a turn once negated. Cut that off.
            let end = (-d.start()).min(start + TAU);
            ProfileCurve::Circle(Circle::new(
                frame,
                circle.radius(),
                ParameterRange::new(start, end)?,
                tolerance,
            )?)
        }
        ProfileCurve::Spline(spline) => ProfileCurve::Spline(spline.reversed()?),
    })
}

/// The loop run the other way, its area negated.
fn reverse_loop(
    ring: ProfileLoop,
    frame: &Frame,
    tolerance: Tolerance,
) -> Result<ProfileLoop, ConstructError> {
    let mut pieces = Vec::with_capacity(ring.edges.len());
    for (edge, source) in ring.edges.into_iter().zip(ring.sources).rev() {
        pieces.push(Piece {
            curve: reverse_curve(into_curve(edge), tolerance)?,
            source,
        });
    }
    let mut reversed = make_loop(pieces, frame)?;
    reversed.area = -ring.area;
    reversed.reversed = true;
    Ok(reversed)
}
