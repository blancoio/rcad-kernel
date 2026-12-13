//! Planar profiles: one outer loop and any number of holes, each a closed ring
//! of curves in one plane, with every curve's p-curve on that plane.

use crate::ConstructError;
use geometry::{
    Circle, Circle2, Curve, Curve2, Frame, GeometryError, Line, Line2, Point2, Point3, Vector2,
    Vector3, Winding,
};
use numeric::Tolerance;
use nurbs::{NurbsCurve, NurbsCurve2, NurbsError};
use std::f64::consts::PI;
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
}

impl ProfileLoop {
    /// The edges in order. Each ends where the next starts, the last at the
    /// first, to within the linear tolerance.
    pub fn edges(&self) -> &[ProfileEdge] {
        &self.edges
    }

    /// For each edge, the index of the caller's curve it was cut from. A
    /// spline with creases gives several edges with the same source.
    pub fn sources(&self) -> &[usize] {
        &self.sources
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
    /// 7. what a p-curve refuses, which is not expected after the last stage.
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

        let mut loops = rings
            .into_iter()
            .map(|(_, pieces)| make_loop(pieces, &frame))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter();
        // The outer loop is first, and `rings` was never empty.
        let outer = loops.next().ok_or(ConstructError::NoPlane)?;
        Ok(Self {
            frame,
            outer,
            holes: loops.collect(),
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
    Ok(ProfileLoop { edges, sources })
}
