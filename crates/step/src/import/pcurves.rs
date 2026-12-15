//! The geometry the file leaves out, worked out in closed form: where each
//! edge's curve is trimmed, each halfedge's p-curve, and a domain for each
//! surface that holds its face.
//!
//! On a plane, `u` and `v` are distances along the frame's x and y axes, so a
//! line's p-curve is a line and a circle's a circle. On a cylinder, `u` is the
//! angle about the axis from the frame's x axis and `v` the height, so a line
//! along the axis maps to `u` fixed and a circle about the axis to `v` fixed.
//! The p-curves of lines and circles come from
//! [`geometry::closed_form_pcurve`]; moving them round a cylinder to meet
//! each other, and the surfaces' domains, are worked out here.

use super::model::{Boundary, EdgeCurve, Model};
use super::spline;
use crate::ImportError;
use crate::shapes::{CurveShape, Placement, SurfaceShape};
use geometry::{
    Circle, Circle2, Cylinder, Frame, Line, Line2, ParameterRange, Plane, Point2, Point3, Vector2,
    Vector3, Winding, closed_form_pcurve,
};
use numeric::Tolerance;
use nurbs::{NurbsCurve, NurbsCurve2, NurbsError};
use std::f64::consts::TAU;

/// A p-curve, with the parameter of its edge's curve.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Pcurve {
    /// `origin + velocity * t`.
    Line { origin: Point2, velocity: Vector2 },
    /// The circle round `centre` that is at `centre + start` when `t = 0`.
    Circle {
        centre: Point2,
        start: Vector2,
        anticlockwise: bool,
    },
    /// The edge's spline curve with the plane's map applied to its control
    /// points, over the same knots and weights.
    Spline(NurbsCurve2),
}

impl Pcurve {
    /// The point at `t`, computed as `Line2` and `Circle2` compute it for
    /// a line, so that a domain from these points holds the p-curve exactly.
    fn line_at(origin: Point2, velocity: Vector2, t: f64) -> Point2 {
        origin + velocity * t
    }
}

/// The domains of a surface, `(start, end)` in `u` and then `v`.
pub(crate) type SurfaceDomain = ((f64, f64), (f64, f64));

/// What the file leaves out, for each entity of a [`Model`] in the same
/// order.
pub(crate) struct Derived {
    /// For each edge, where its curve starts and ends.
    pub edge_domains: Vec<(f64, f64)>,
    /// For each halfedge, its p-curve on its face's surface.
    pub pcurves: Vec<Pcurve>,
    pub surface_domains: Vec<SurfaceDomain>,
    /// For each edge, its curve with its frame or unit direction.
    pub curves: Vec<Curve>,
    /// For each face, its surface with its frame.
    pub surfaces: Vec<Surface>,
    /// For each halfedge, the arc in millimetres that its p-curve was moved
    /// round a cylinder to meet its neighbours, net of whole turns: the
    /// radius times the remainder, in `(-π, π]`, of the total change in its
    /// `u`. Zero on a plane, and for a p-curve that was not moved.
    pub slides: Vec<f64>,
}

fn frame(placement: &Placement, tolerance: Tolerance) -> Result<Frame, geometry::GeometryError> {
    Frame::new(
        placement.origin,
        placement.axis,
        placement.ref_direction,
        tolerance,
    )
}

/// The angle of `offset` about `frame`'s z axis, from its x axis, in
/// `(-π, π]`. Negative zero is made zero, so that a domain starts at `0.0`.
fn angle(frame: &Frame, offset: Vector3) -> f64 {
    offset.dot(frame.y_axis()).atan2(offset.dot(frame.x_axis())) + 0.0
}

/// The step to which the angles of circles are rounded: 2^-47 rad, about
/// 7e-15 rad, which moves a point on a circle of a kilometre by under 1e-8
/// mm. The `f64` nearest 2π is a whole number of these steps, and so is any
/// angle under 32 rad in size that is a sum of them, exactly. So a closed
/// circle's domain, and its p-curve on a cylinder, span exactly `TAU`, and a
/// domain of one turn that starts on the grid holds it.
///
/// It is the grid [`geometry::closed_form_pcurve`] starts a circle's p-curve
/// on, which `geometry` keeps private; the seam walk below rounds to it too,
/// and a test checks that the two agree.
const GRID: f64 = 1.0 / (1u64 << 47) as f64;

/// `x` rounded to the nearest multiple of [`GRID`].
fn on_grid(x: f64) -> f64 {
    (x / GRID).round() * GRID
}

/// A curve with its frame or unit direction worked out once.
pub(crate) enum Curve {
    Line {
        origin: Point3,
        direction: Vector3,
    },
    Circle {
        frame: Frame,
        radius: f64,
    },
    /// Clamped, and cut to the part between the edge's vertices.
    Spline(NurbsCurve),
}

pub(crate) enum Surface {
    Plane(Frame),
    Cylinder { frame: Frame, radius: f64 },
}

pub(crate) fn derive(model: &Model, tolerance: Tolerance) -> Result<Derived, ImportError> {
    // A spline is read on a plane only.
    for h in &model.halfedges {
        let face = &model.faces[model.loops[h.parent_loop].face];
        if let (EdgeCurve::Spline(spline), SurfaceShape::Cylinder { .. }) =
            (&model.edges[h.edge].curve, &face.surface)
        {
            return Err(ImportError::Unsupported {
                keyword: spline.keyword.clone(),
                instance: spline.instance,
            });
        }
    }
    let mut curves = Vec::new();
    for edge in &model.edges {
        let shape = match &edge.curve {
            EdgeCurve::Analytic(shape) => shape,
            EdgeCurve::Spline(spline) => {
                let closed = edge.curve_start == edge.curve_end;
                curves.push(Curve::Spline(spline::trim(
                    spline,
                    model.vertices[edge.curve_start].position,
                    model.vertices[edge.curve_end].position,
                    closed,
                    &edge.tag,
                    tolerance,
                )?));
                continue;
            }
        };
        let geometry_error = |error| ImportError::Geometry {
            keyword: curve_keyword(shape).to_string(),
            instance: edge.curve_instance,
            error,
        };
        curves.push(match shape {
            CurveShape::Line { origin, direction } => Curve::Line {
                origin: *origin,
                direction: direction.normalized().map_err(geometry_error)?,
            },
            CurveShape::Circle { placement, radius } => Curve::Circle {
                frame: frame(placement, tolerance).map_err(geometry_error)?,
                radius: *radius,
            },
        });
    }
    let mut surfaces = Vec::new();
    for face in &model.faces {
        let geometry_error = |error| ImportError::Geometry {
            keyword: surface_keyword(&face.surface).to_string(),
            instance: face.surface_instance,
            error,
        };
        surfaces.push(match &face.surface {
            SurfaceShape::Plane(p) => Surface::Plane(frame(p, tolerance).map_err(geometry_error)?),
            SurfaceShape::Cylinder { placement, radius } => Surface::Cylinder {
                frame: frame(placement, tolerance).map_err(geometry_error)?,
                radius: *radius,
            },
        });
    }

    let mut edge_domains = Vec::new();
    for (edge, curve) in model.edges.iter().zip(&curves) {
        let start = model.vertices[edge.curve_start].position;
        let end = model.vertices[edge.curve_end].position;
        let closed = edge.curve_start == edge.curve_end;
        let malformed = |detail: &str| ImportError::Malformed {
            keyword: edge.tag.keyword.clone(),
            instance: edge.tag.instance,
            detail: detail.to_string(),
        };
        edge_domains.push(match curve {
            Curve::Line { origin, direction } => {
                if closed {
                    return Err(malformed("a line cannot close on itself"));
                }
                let (t0, t1) = (
                    (start - *origin).dot(*direction),
                    (end - *origin).dot(*direction),
                );
                if t0.partial_cmp(&t1) != Some(std::cmp::Ordering::Less) {
                    return Err(malformed("its vertices run against its curve"));
                }
                (t0, t1)
            }
            // On the grid; see `GRID`.
            Curve::Circle { frame, .. } => {
                let a0 = on_grid(angle(frame, start - frame.origin()));
                if closed {
                    (a0, a0 + TAU)
                } else {
                    let span = (angle(frame, end - frame.origin()) - a0).rem_euclid(TAU);
                    let a1 = on_grid(a0 + span);
                    if a1 <= a0 {
                        return Err(malformed("its vertices are at one angle on its circle"));
                    }
                    (a0, a1)
                }
            }
            Curve::Spline(spline) => (spline.domain().start(), spline.domain().end()),
        });
    }

    let mut pcurves = Vec::with_capacity(model.halfedges.len());
    for h in &model.halfedges {
        let face = model.loops[h.parent_loop].face;
        let edge = &model.edges[h.edge];
        let off = || ImportError::CurveOffSurface {
            edge: edge.tag.instance,
            face: model.faces[face].tag.instance,
        };
        pcurves.push(match (&curves[h.edge], &surfaces[face]) {
            (Curve::Spline(spline), Surface::Plane(plane)) => {
                Pcurve::Spline(spline.pcurve_on_plane(plane, tolerance).map_err(
                    |error| match error {
                        NurbsError::NotOnPlane { .. } => off(),
                        other => ImportError::Malformed {
                            keyword: edge_keyword(&edge.curve),
                            instance: edge.curve_instance,
                            detail: other.to_string(),
                        },
                    },
                )?)
            }
            (curve, surface) => match &edge.curve {
                EdgeCurve::Analytic(shape) => pcurve(shape, curve, surface),
                EdgeCurve::Spline(_) => None,
            }
            .ok_or_else(off)?,
        });
    }

    // Where each line p-curve is in `u` in closed form, before any is moved.
    // On a cylinder every p-curve is a line; on a plane none is moved.
    let closed_form: Vec<Option<f64>> = pcurves.iter().map(line_u).collect();

    let mut surface_domains = Vec::new();
    for (index, face) in model.faces.iter().enumerate() {
        let domain = match &surfaces[index] {
            Surface::Plane(frame) => plane_domain(model, &edge_domains, &pcurves, frame, index),
            Surface::Cylinder { frame, radius } => {
                // The angle whose arc on the cylinder is the linear tolerance.
                let slack = tolerance.linear() / radius;
                cylinder_domain(model, &edge_domains, &mut pcurves, frame, slack, index)
                    .ok_or_else(|| ImportError::Malformed {
                        keyword: face.tag.keyword.clone(),
                        instance: face.tag.instance,
                        detail: "a face on a cylinder must have edges".to_string(),
                    })?
            }
        };
        let widen = |(a, b): (f64, f64)| (a - tolerance.linear(), b + tolerance.linear());
        surface_domains.push(match &surfaces[index] {
            Surface::Plane(_) => (widen(domain.0), widen(domain.1)),
            // An angle is not widened: a full turn must stay one.
            Surface::Cylinder { .. } => (domain.0, widen(domain.1)),
        });
    }

    let slides = model
        .halfedges
        .iter()
        .zip(pcurves.iter().zip(&closed_form))
        .map(|(h, (pcurve, &before))| {
            let face = model.loops[h.parent_loop].face;
            match (&surfaces[face], line_u(pcurve), before) {
                (Surface::Cylinder { radius, .. }, Some(after), Some(before)) => {
                    net_arc(*radius, after - before)
                }
                _ => 0.0,
            }
        })
        .collect();

    Ok(Derived {
        edge_domains,
        pcurves,
        surface_domains,
        curves,
        surfaces,
        slides,
    })
}

/// The `u` of a line p-curve at `t = 0`, which is what moving it round a
/// cylinder changes. A circle or a spline has none: each is only ever on a
/// plane.
fn line_u(pcurve: &Pcurve) -> Option<f64> {
    match pcurve {
        Pcurve::Line { origin, .. } => Some(origin.u),
        Pcurve::Circle { .. } | Pcurve::Spline(_) => None,
    }
}

/// The arc, at `radius`, of a move of `moved` radians round the axis, net of
/// whole turns: `radius` times how far `moved` is from the nearest whole
/// turn, so at most half a turn.
fn net_arc(radius: f64, moved: f64) -> f64 {
    let residual = moved - (moved / TAU).round() * TAU;
    radius * residual.abs()
}

/// The keyword of an edge's curve: that of its spline's instance, or of its
/// line or circle.
pub(crate) fn edge_keyword(curve: &EdgeCurve) -> String {
    match curve {
        EdgeCurve::Analytic(shape) => curve_keyword(shape).to_string(),
        EdgeCurve::Spline(spline) => spline.keyword.clone(),
    }
}

pub(crate) fn curve_keyword(curve: &CurveShape) -> &'static str {
    match curve {
        CurveShape::Line { .. } => "LINE",
        CurveShape::Circle { .. } => "CIRCLE",
    }
}

pub(crate) fn surface_keyword(surface: &SurfaceShape) -> &'static str {
    match surface {
        SurfaceShape::Plane(_) => "PLANE",
        SurfaceShape::Cylinder { .. } => "CYLINDRICAL_SURFACE",
    }
}

/// The p-curve of the edge's line or circle on `surface`, from
/// [`geometry::closed_form_pcurve`], or `None` if it has none: a line square
/// to a plane or along a cylinder's circles, or a circle whose axis is
/// square to the plane's normal or the cylinder's axis. How far the curve is
/// from the surface is not checked here.
///
/// The function reads only where each shape is and which way it faces. So
/// each is built with a length of one millimetre or a whole turn, and a
/// circle or cylinder with a radius of one, at the kernel's tolerance, and a
/// circle's start is scaled by its radius after: a domain or radius that a
/// constructor refuses is refused where its record is built, as it was
/// before import called the function, not here. The line is built from the
/// file's direction, which its constructor normalizes as [`Curve::Line`]'s
/// was. Each p-curve takes its edge's domain when its record is built.
fn pcurve(shape: &CurveShape, curve: &Curve, surface: &Surface) -> Option<Pcurve> {
    let t = Tolerance::default();
    let unit = ParameterRange::new(0.0, 1.0).ok()?;
    let turn = ParameterRange::FULL_TURN;
    let (curve, radius): (Box<dyn geometry::Curve>, f64) = match (shape, curve) {
        (CurveShape::Line { origin, direction }, _) => {
            (Box::new(Line::new(*origin, *direction, unit, t).ok()?), 1.0)
        }
        (CurveShape::Circle { .. }, Curve::Circle { frame, radius }) => {
            (Box::new(Circle::new(*frame, 1.0, turn, t).ok()?), *radius)
        }
        _ => return None,
    };
    let surface: Box<dyn geometry::Surface> = match surface {
        Surface::Plane(frame) => Box::new(Plane::new(*frame, unit, unit, t).ok()?),
        Surface::Cylinder { frame, .. } => {
            Box::new(Cylinder::new(*frame, 1.0, turn, unit, t).ok()?)
        }
    };
    let found = closed_form_pcurve(curve.as_ref(), surface.as_ref(), t)?;
    let found = found.as_any();
    if let Some(line) = found.downcast_ref::<Line2>() {
        return Some(Pcurve::Line {
            origin: line.origin(),
            velocity: line.velocity(),
        });
    }
    let circle = found.downcast_ref::<Circle2>()?;
    Some(Pcurve::Circle {
        centre: circle.centre(),
        start: circle.start() * radius,
        anticlockwise: circle.winding() == Winding::CounterClockwise,
    })
}

/// The halfedges of the face's loops, loop by loop, and its lone vertices.
fn face_loops(model: &Model, face: usize) -> impl Iterator<Item = &Boundary> {
    model.faces[face]
        .loops
        .iter()
        .map(|&l| &model.loops[l].boundary)
}

/// Where a halfedge's p-curve starts and ends, in the direction the
/// halfedge runs.
fn ends(model: &Model, domains: &[(f64, f64)], pcurve: &Pcurve, h: usize) -> (Point2, Point2) {
    let (t0, t1) = domains[model.halfedges[h].edge];
    let at = |t| match pcurve {
        Pcurve::Line { origin, velocity } => Pcurve::line_at(*origin, *velocity, t),
        // Only for planes, where the whole circle is bounded below.
        Pcurve::Circle { centre, .. } => *centre,
        Pcurve::Spline(spline) => spline
            .point_at(t)
            .unwrap_or_else(|_| spline.control_points()[0]),
    };
    if model.halfedges[h].forwards {
        (at(t0), at(t1))
    } else {
        (at(t1), at(t0))
    }
}

/// Grows `range` to hold `x`.
fn include(range: &mut Option<(f64, f64)>, x: f64) {
    *range = Some(match *range {
        None => (x, x),
        Some((a, b)) => (a.min(x), b.max(x)),
    });
}

/// The smallest rectangle round every p-curve and lone vertex of the face,
/// before widening. A circle is bounded as a whole circle.
fn plane_domain(
    model: &Model,
    domains: &[(f64, f64)],
    pcurves: &[Pcurve],
    frame: &Frame,
    face: usize,
) -> SurfaceDomain {
    let (mut u, mut v) = (None, None);
    let mut add = |p: Point2| {
        include(&mut u, p.u);
        include(&mut v, p.v);
    };
    for boundary in face_loops(model, face) {
        match boundary {
            Boundary::Vertex(vertex) => {
                let offset = model.vertices[*vertex].position - frame.origin();
                add(Point2::new(
                    offset.dot(frame.x_axis()),
                    offset.dot(frame.y_axis()),
                ));
            }
            Boundary::HalfEdges(halfedges) => {
                for &h in halfedges {
                    match &pcurves[h] {
                        Pcurve::Circle { centre, start, .. } => {
                            let r = start.length();
                            add(Point2::new(centre.u - r, centre.v - r));
                            add(Point2::new(centre.u + r, centre.v + r));
                        }
                        // The control points hold the curve.
                        Pcurve::Spline(spline) => {
                            spline.control_points().iter().for_each(|&p| add(p));
                        }
                        line => {
                            let (a, b) = ends(model, domains, line, h);
                            add(a);
                            add(b);
                        }
                    }
                }
            }
        }
    }
    // Every face has a loop, so both are set.
    (u.unwrap_or((0.0, 0.0)), v.unwrap_or((0.0, 0.0)))
}

/// Moves `pcurve` round the cylinder by `du` in `u`.
fn slide(pcurve: &mut Pcurve, du: f64) {
    if let Pcurve::Line { origin, .. } = pcurve {
        origin.u += du;
    }
}

/// Moves each p-curve of the face round the cylinder by whole turns, so that
/// each loop is continuous in `u` and its holes lie within its outer loop's
/// span, and returns the range of `u` and `v` they cover. `None` if the face
/// has no edges, which leaves its extent round the cylinder unknown.
///
/// `slack` is the angle within which two p-curve ends at one vertex are the
/// same, and a span is a full turn: the linear tolerance over the radius. A
/// p-curve that starts within it of where the one before it ended is moved
/// to start there: exactly for a line along the axis, to the [`GRID`] for a
/// circle. A face whose p-curves span a full turn to within it, strictly
/// (`<`), gets a `u` domain of exactly one turn, and the p-curves that end
/// past that turn are moved back into it. A span at or past a turn plus
/// `slack` is left as it is, for the cylinder to refuse.
fn cylinder_domain(
    model: &Model,
    domains: &[(f64, f64)],
    pcurves: &mut [Pcurve],
    frame: &Frame,
    slack: f64,
    face: usize,
) -> Option<SurfaceDomain> {
    let shift = |pcurve: &mut Pcurve, turns: f64| slide(pcurve, turns * TAU);
    let mut u: Option<(f64, f64)> = None;
    let mut v: Option<(f64, f64)> = None;
    let mut lone = Vec::new();
    for (index, boundary) in face_loops(model, face).enumerate() {
        let halfedges = match boundary {
            Boundary::Vertex(vertex) => {
                lone.push(model.vertices[*vertex].position - frame.origin());
                continue;
            }
            Boundary::HalfEdges(halfedges) => halfedges,
        };
        // Each p-curve starts where the one before it ended, to within whole
        // turns, so those turns are taken off; and then, within `slack`, the
        // rest, so that the two meet.
        let mut last_end: Option<f64> = None;
        let mut loop_u: Option<(f64, f64)> = None;
        for &h in halfedges {
            // The first starts at its vertex's angle, in `(-π, π]`.
            let target = match last_end {
                Some(end) => end,
                None => {
                    let vertex = model.vertices[model.halfedges[h].origin].position;
                    angle(frame, vertex - frame.origin())
                }
            };
            let (start, _) = ends(model, domains, &pcurves[h], h);
            shift(&mut pcurves[h], ((target - start.u) / TAU).round());
            if last_end.is_some() {
                let (start, _) = ends(model, domains, &pcurves[h], h);
                let rest = target - start.u;
                if rest.abs() < slack {
                    match &mut pcurves[h] {
                        Pcurve::Line { origin, velocity } if velocity.u == 0.0 => {
                            origin.u = target;
                        }
                        other => slide(other, on_grid(rest)),
                    }
                }
            }
            let (start, end) = ends(model, domains, &pcurves[h], h);
            include(&mut loop_u, start.u);
            include(&mut loop_u, end.u);
            last_end = Some(end.u);
        }
        // A hole is moved, as a whole, to start within a turn of the outer
        // loop's lowest `u`.
        if let (Some((outer_low, _)), Some((low, _))) = (u, loop_u)
            && index > 0
        {
            let turns = ((outer_low - low) / TAU).ceil();
            for &h in halfedges {
                shift(&mut pcurves[h], turns);
            }
        }
        for &h in halfedges {
            let (start, end) = ends(model, domains, &pcurves[h], h);
            for p in [start, end] {
                include(&mut u, p.u);
                include(&mut v, p.v);
            }
        }
    }
    let (low, _) = u?;
    for offset in lone {
        let a = angle(frame, offset);
        include(&mut u, a + ((low - a) / TAU).ceil() * TAU);
        include(&mut v, offset.dot(frame.z_axis()));
    }
    let (low, high) = u?;
    if (high - (low + TAU)).abs() < slack {
        // On the grid, `start + TAU` is exact, so the domain is exactly one
        // turn and a circle's p-curve, which spans exactly `TAU`, fits it.
        let start = (low / GRID).floor() * GRID;
        if let Some(end) = fit_turn(model, domains, pcurves, face, start) {
            return Some(((start, end), v?));
        }
    }
    Some(((low, high), v?))
}

/// Moves every p-curve of the face that ends past `start + TAU` back by the
/// difference: a line along the axis to it, any other by an exact multiple
/// of the [`GRID`]. The end of the turn if every p-curve then lies in it.
fn fit_turn(
    model: &Model,
    domains: &[(f64, f64)],
    pcurves: &mut [Pcurve],
    face: usize,
    start: f64,
) -> Option<f64> {
    let end = start + TAU;
    let u_range = |pcurves: &[Pcurve], h: usize| {
        let (a, b) = ends(model, domains, &pcurves[h], h);
        (a.u.min(b.u), a.u.max(b.u))
    };
    let mut fits = true;
    for boundary in face_loops(model, face) {
        let Boundary::HalfEdges(halfedges) = boundary else {
            continue;
        };
        for &h in halfedges {
            let (_, high) = u_range(pcurves, h);
            if high > end {
                match &mut pcurves[h] {
                    Pcurve::Line { origin, velocity } if velocity.u == 0.0 => origin.u = end,
                    other => slide(other, on_grid(end - high)),
                }
            }
            let (low, high) = u_range(pcurves, h);
            fits &= start <= low && high <= end;
        }
    }
    fits.then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use geometry::{
        Circle, Circle2, Cylinder, Line, Line2, ParameterRange, Plane, Winding, closed_form_pcurve,
    };

    fn at(origin: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Frame {
        let [a, b, c] = origin;
        Frame::new(
            Point3::new(a, b, c),
            Vector3::new(z[0], z[1], z[2]),
            Vector3::new(x[0], x[1], x[2]),
            Tolerance::default(),
        )
        .unwrap()
    }

    fn planes() -> Vec<Frame> {
        vec![
            at([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            at([10.0, -20.0, 30.0], [1.0, 2.0, 3.0], [1.0, 0.0, 0.0]),
            at([-3.5, 7.25, 0.125], [-2.0, 1.0, 0.5], [0.3, 0.4, -0.2]),
        ]
    }

    fn cylinders() -> Vec<(Frame, f64)> {
        vec![
            (at([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), 1.0),
            (at([1.0, 2.0, 3.0], [0.3, -0.5, 0.8], [1.0, 1.0, 0.0]), 2.5),
            (at([0.0; 3], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]), 1.0),
        ]
    }

    /// Lines as the file gives them: origin and a direction of any length.
    fn lines() -> Vec<(Point3, Vector3)> {
        [
            ([1.5, -2.25, 4.0], [3.0, -1.0, 2.0]),
            ([12.0, -19.0, 29.5], [2.0, -1.0, 0.0]),
            ([0.1, 0.2, 0.3], [0.0, 0.0, -7.0]),
            // On the third cylinder, a ruling whose angle comes out of
            // `atan2` as negative zero.
            ([-1.0, 0.0, -0.0], [0.0, 0.0, 1.0]),
            ([2.0, 0.0, 0.0], [1.0, 1.0, 0.0]),
            ([1.1, -0.7, 2.0], [0.9, -1.5, 2.4]),
            // Normalized twice, this direction changes in its last bits.
            ([-0.5, 1.25, 2.0], [0.8, -2.1, 3.6]),
        ]
        .into_iter()
        .map(|([a, b, c], [x, y, z])| (Point3::new(a, b, c), Vector3::new(x, y, z)))
        .collect()
    }

    fn circles() -> Vec<(Frame, f64)> {
        vec![
            (at([1.0, 2.0, 3.0], [1.0, 2.0, 3.0], [1.0, 0.0, 0.0]), 2.5),
            (at([0.0, 0.0, 5.0], [0.0, 0.0, -1.0], [0.6, 0.8, 0.0]), 1.0),
            (at([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 1.0),
            (at([1.0, 2.0, 3.0], [0.3, -0.5, 0.8], [0.2, 0.7, 1.0]), 2.5),
            (
                at(
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0, 1.0],
                    [1f64.cos(), 1f64.sin(), 0.0],
                ),
                1.0,
            ),
        ]
    }

    fn surfaces() -> Vec<(Surface, Box<dyn geometry::Surface>)> {
        let t = Tolerance::default();
        let wide = ParameterRange::new(-1e3, 1e3).unwrap();
        let mut all: Vec<(Surface, Box<dyn geometry::Surface>)> = Vec::new();
        for p in planes() {
            let plane = Plane::new(p, wide, wide, t).unwrap();
            all.push((Surface::Plane(p), Box::new(plane)));
        }
        for (c, radius) in cylinders() {
            let cylinder = Cylinder::new(c, radius, ParameterRange::FULL_TURN, wide, t).unwrap();
            all.push((Surface::Cylinder { frame: c, radius }, Box::new(cylinder)));
        }
        all
    }

    /// Each curve as the file gives it, as import works it out, and as
    /// `geometry` builds it.
    fn curves() -> Vec<(CurveShape, Curve, Box<dyn geometry::Curve>)> {
        let t = Tolerance::default();
        let mut all: Vec<(CurveShape, Curve, Box<dyn geometry::Curve>)> = Vec::new();
        for (origin, direction) in lines() {
            let line = Line::new(
                origin,
                direction,
                ParameterRange::new(-5.0, 5.0).unwrap(),
                t,
            );
            let shape = CurveShape::Line { origin, direction };
            let direction = direction.normalized().unwrap();
            all.push((
                shape,
                Curve::Line { origin, direction },
                Box::new(line.unwrap()),
            ));
        }
        for (frame, radius) in circles() {
            let circle = Circle::new(frame, radius, ParameterRange::FULL_TURN, t);
            all.push((
                circle_shape(&frame, radius),
                Curve::Circle { frame, radius },
                Box::new(circle.unwrap()),
            ));
        }
        all
    }

    fn circle_shape(frame: &Frame, radius: f64) -> CurveShape {
        CurveShape::Circle {
            placement: Placement {
                origin: frame.origin(),
                axis: frame.z_axis(),
                ref_direction: frame.x_axis(),
            },
            radius,
        }
    }

    fn bits(p: Point2, v: Vector2) -> [u64; 4] {
        [p.u, p.v, v.u, v.v].map(f64::to_bits)
    }

    /// The p-curve the public function gives, in import's terms.
    fn public(curve: &dyn geometry::Curve, surface: &dyn geometry::Surface) -> Option<Pcurve> {
        let p = closed_form_pcurve(curve, surface, Tolerance::default())?;
        let p = p.as_any();
        if let Some(line) = p.downcast_ref::<Line2>() {
            return Some(Pcurve::Line {
                origin: line.origin(),
                velocity: line.velocity(),
            });
        }
        let circle = p.downcast_ref::<Circle2>().unwrap();
        Some(Pcurve::Circle {
            centre: circle.centre(),
            start: circle.start(),
            anticlockwise: circle.winding() == Winding::CounterClockwise,
        })
    }

    fn pcurve_bits(p: &Option<Pcurve>) -> Option<([u64; 4], Option<bool>)> {
        match p {
            None => None,
            Some(Pcurve::Line { origin, velocity }) => Some((bits(*origin, *velocity), None)),
            Some(Pcurve::Circle {
                centre,
                start,
                anticlockwise,
            }) => Some((bits(*centre, *start), Some(*anticlockwise))),
            Some(Pcurve::Spline(_)) => unreachable!(),
        }
    }

    // Import's p-curve is the public function's on the shapes as they are,
    // bit for bit: building them with a unit length and radius changes
    // nothing it reads.
    #[test]
    fn import_gives_the_public_function_s_pcurves_bit_for_bit() {
        let (mut some, mut none) = (0, 0);
        for (i, (shape, curve, built)) in curves().iter().enumerate() {
            for (j, (surface, form)) in surfaces().iter().enumerate() {
                let ours = pcurve_bits(&pcurve(shape, curve, surface));
                let theirs = pcurve_bits(&public(built.as_ref(), form.as_ref()));
                assert_eq!(ours, theirs, "curve {i} on surface {j}");
                if ours.is_some() { some += 1 } else { none += 1 }
            }
        }
        assert!(
            some > 50 && none >= 5,
            "{some} with a p-curve, {none} without"
        );
    }

    // A radius the circle's constructor refuses still gives a p-curve on a
    // plane, its start scaled by the radius, as before import called the
    // function; the circle's record refuses it later.
    #[test]
    fn a_refused_radius_scales_the_start_on_a_plane() {
        let (frame, _) = circles()[0];
        let curve = |radius| Curve::Circle { frame, radius };
        for plane in planes() {
            let plane = Surface::Plane(plane);
            let at = |radius| match pcurve(&circle_shape(&frame, radius), &curve(radius), &plane) {
                Some(Pcurve::Circle { start, .. }) => start,
                other => panic!("{other:?}"),
            };
            let start = at(2.5);
            let reversed = at(-2.5);
            assert_eq!(reversed.u.to_bits(), (-start.u).to_bits());
            assert_eq!(reversed.v.to_bits(), (-start.v).to_bits());
            let zero = at(0.0);
            assert_eq!(zero.u.to_bits(), (0.0f64).copysign(start.u).to_bits());
            assert_eq!(zero.v.to_bits(), (0.0f64).copysign(start.v).to_bits());
        }
    }

    #[test]
    fn the_negative_zero_ruling_is_in_the_table() {
        let (frame, _) = &cylinders()[2];
        let (origin, _) = lines()[3];
        let offset = origin - frame.origin();
        let y = offset.dot(frame.y_axis());
        assert!(y == 0.0 && y.is_sign_negative());
        assert!(
            offset
                .dot(frame.y_axis())
                .atan2(offset.dot(frame.x_axis()))
                .is_sign_negative()
        );
    }

    // Import's grid and the public function's agree: a circle's p-curve on a
    // cylinder starts at import's `on_grid` of its angle, which the seam walk
    // then works from.
    #[test]
    fn a_circle_on_a_cylinder_starts_on_import_s_grid() {
        for (c, radius) in cylinders() {
            let wide = ParameterRange::new(-1e3, 1e3).unwrap();
            let cylinder = Cylinder::new(
                c,
                radius,
                ParameterRange::FULL_TURN,
                wide,
                Tolerance::default(),
            )
            .unwrap();
            for (frame, r) in circles() {
                let circle =
                    Circle::new(frame, r, ParameterRange::FULL_TURN, Tolerance::default()).unwrap();
                if let Some(Pcurve::Line { origin, .. }) = public(&circle, &cylinder) {
                    let u = on_grid(angle(&c, frame.x_axis()));
                    assert_eq!(origin.u.to_bits(), u.to_bits());
                }
            }
        }
    }

    // `fit_turn` relies on a turn being a whole number of grid steps, which
    // is a fact about the `f64` nearest 2π.
    #[test]
    fn a_turn_is_a_whole_number_of_grid_steps() {
        let steps = TAU / GRID;
        assert_eq!(steps, steps.round());
        assert_eq!(on_grid(TAU), TAU);
    }

    // A move counts as its distance from the nearest whole turn, either way
    // round, at the radius.
    #[test]
    fn a_move_counts_net_of_whole_turns_and_either_way_round() {
        assert_eq!(net_arc(2.0, 0.0), 0.0);
        assert_eq!(net_arc(2.0, 1e-3), 2e-3);
        assert_eq!(net_arc(2.0, -1e-3), 2e-3);
        for turns in [1.0, -1.0, 3.0] {
            for d in [1e-3, -1e-3] {
                let arc = net_arc(1.0, turns * TAU + d);
                assert!((arc - 1e-3).abs() < 1e-14, "{turns} turns and {d}: {arc}");
            }
        }
    }

    // Half a turn is where the nearest whole turn changes: just under, at and
    // just over it, either way round, the move counts as half a turn.
    #[test]
    fn a_move_of_half_a_turn_counts_as_half_a_turn_on_both_sides() {
        use std::f64::consts::PI;
        for moved in [PI.next_down(), PI, PI.next_up()] {
            for moved in [moved, -moved] {
                let arc = net_arc(1.0, moved);
                assert!((arc - PI).abs() <= 4.0 * f64::EPSILON, "{moved}: {arc}");
                assert!(arc <= PI.next_up(), "{moved}: {arc}");
            }
        }
    }

    // Sums of grid values under 32 in size are exact, so a circle's p-curve
    // spans exactly one turn.
    #[test]
    fn grid_values_add_exactly() {
        for a in [-3.0, -0.3, 0.0, 1e-9, 2.5, 3.1] {
            let t0 = on_grid(a);
            let t1 = t0 + TAU;
            assert_eq!(t1 - t0, TAU);
            for o in [-3.1, -1.0, 0.7, 3.0] {
                let o = on_grid(o);
                assert_eq!((o + t1) - (o + t0), TAU);
                assert_eq!((o - t0) - (o - t1), TAU);
            }
        }
    }
}
