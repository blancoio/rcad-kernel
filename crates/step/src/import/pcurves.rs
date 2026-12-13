//! The geometry the file leaves out, worked out in closed form: where each
//! edge's curve is trimmed, each halfedge's p-curve, and a domain for each
//! surface that holds its face.
//!
//! On a plane, `u` and `v` are distances along the frame's x and y axes, so a
//! line's p-curve is a line and a circle's a circle. On a cylinder, `u` is the
//! angle about the axis from the frame's x axis and `v` the height, so a line
//! along the axis maps to `u` fixed and a circle about the axis to `v` fixed.

use super::model::{Boundary, Model};
use crate::ImportError;
use crate::shapes::{CurveShape, Placement, SurfaceShape};
use geometry::{
    ANGLE_GRID, Circle, ClosedFormPcurve, Cylinder, Frame, GeometryError, Line, ParameterRange,
    PcurveError, Plane, Point2, Point3, Vector2, Vector3, Winding, closed_form_pcurve,
    on_angle_grid,
};
use numeric::Tolerance;
use std::f64::consts::TAU;

/// A p-curve, with the parameter of its edge's curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Pcurve {
    /// `origin + velocity * t`.
    Line { origin: Point2, velocity: Vector2 },
    /// The circle round `centre` that is at `centre + start` when `t = 0`.
    Circle {
        centre: Point2,
        start: Vector2,
        anticlockwise: bool,
    },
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

/// A curve with its frame or unit direction worked out once.
pub(crate) enum Curve {
    Line { origin: Point3, direction: Vector3 },
    Circle { frame: Frame, radius: f64 },
}

pub(crate) enum Surface {
    Plane(Frame),
    Cylinder { frame: Frame, radius: f64 },
}

pub(crate) fn derive(model: &Model, tolerance: Tolerance) -> Result<Derived, ImportError> {
    let mut curves = Vec::new();
    for edge in &model.edges {
        let geometry_error = |error| ImportError::Geometry {
            keyword: curve_keyword(&edge.curve).to_string(),
            instance: edge.curve_instance,
            error,
        };
        curves.push(match &edge.curve {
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
            // On the grid; see `ANGLE_GRID`.
            Curve::Circle { frame, .. } => {
                let a0 = on_angle_grid(angle(frame, start - frame.origin()));
                if closed {
                    (a0, a0 + TAU)
                } else {
                    let span = (angle(frame, end - frame.origin()) - a0).rem_euclid(TAU);
                    let a1 = on_angle_grid(a0 + span);
                    if a1 <= a0 {
                        return Err(malformed("its vertices are at one angle on its circle"));
                    }
                    (a0, a1)
                }
            }
        });
    }

    // The shapes `geometry` works the p-curves out from. Each curve has its
    // edge's own domain, so a curve that is too short is refused here.
    let mut shapes: Vec<Box<dyn geometry::Curve>> = Vec::new();
    for (edge, &(t0, t1)) in model.edges.iter().zip(&edge_domains) {
        let geometry_error = |error| ImportError::Geometry {
            keyword: curve_keyword(&edge.curve).to_string(),
            instance: edge.curve_instance,
            error,
        };
        let domain = ParameterRange::new(t0, t1).map_err(geometry_error)?;
        shapes.push(match &edge.curve {
            // The line normalizes its direction itself, once, as `Curve` did.
            CurveShape::Line { origin, direction } => {
                Box::new(Line::new(*origin, *direction, domain, tolerance).map_err(geometry_error)?)
            }
            CurveShape::Circle { placement, radius } => {
                let frame = frame(placement, tolerance).map_err(geometry_error)?;
                Box::new(Circle::new(frame, *radius, domain, tolerance).map_err(geometry_error)?)
            }
        });
    }
    // The domains of a surface are not read: a turn and a unit height.
    let mut sheets: Vec<Box<dyn geometry::Surface>> = Vec::new();
    for (face, surface) in model.faces.iter().zip(&surfaces) {
        let geometry_error = |error| ImportError::Geometry {
            keyword: surface_keyword(&face.surface).to_string(),
            instance: face.surface_instance,
            error,
        };
        let unit = ParameterRange::new(0.0, 1.0).map_err(geometry_error)?;
        sheets.push(match surface {
            Surface::Plane(frame) => {
                Box::new(Plane::new(*frame, unit, unit, tolerance).map_err(geometry_error)?)
            }
            Surface::Cylinder { frame, radius } => Box::new(
                Cylinder::new(*frame, *radius, ParameterRange::FULL_TURN, unit, tolerance)
                    .map_err(geometry_error)?,
            ),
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
        let found =
            pcurve(shapes[h.edge].as_ref(), sheets[face].as_ref(), tolerance).map_err(|error| {
                ImportError::Geometry {
                    keyword: curve_keyword(&edge.curve).to_string(),
                    instance: edge.curve_instance,
                    error,
                }
            })?;
        pcurves.push(found.ok_or_else(off)?);
    }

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

    Ok(Derived {
        edge_domains,
        pcurves,
        surface_domains,
        curves,
        surfaces,
    })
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

/// The p-curve of `curve` on `surface`, from `geometry`. The geometry shapes
/// are `curve` and `surface` built again: the curve with its edge's domain,
/// the surface with a placeholder domain, which `closed_form_pcurve` does not
/// read. A curve that cannot lie on the surface at all, a line across a
/// plane's normal or a cylinder's axis or a circle whose axis is square to
/// it, is `None`. How far a curve that can lie on the surface is from it is
/// not checked here.
fn pcurve(
    curve: &dyn geometry::Curve,
    surface: &dyn geometry::Surface,
    tolerance: Tolerance,
) -> Result<Option<Pcurve>, GeometryError> {
    match closed_form_pcurve(curve, surface, tolerance) {
        Ok(ClosedFormPcurve::Line(l)) => Ok(Some(Pcurve::Line {
            origin: l.origin(),
            velocity: l.velocity(),
        })),
        Ok(ClosedFormPcurve::Circle(c)) => Ok(Some(Pcurve::Circle {
            centre: c.centre(),
            start: c.start(),
            anticlockwise: c.winding() == Winding::CounterClockwise,
        })),
        // The importer reads no ellipses, so none is built; one would be a
        // curve it cannot place.
        Ok(ClosedFormPcurve::Ellipse(_))
        | Err(PcurveError::NoClosedForm | PcurveError::CannotLie) => Ok(None),
        Err(PcurveError::Geometry(error)) => Err(error),
    }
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
    let at = |t| match *pcurve {
        Pcurve::Line { origin, velocity } => Pcurve::line_at(origin, velocity, t),
        // Only for planes, where the whole circle is bounded below.
        Pcurve::Circle { centre, .. } => centre,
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
                    match pcurves[h] {
                        Pcurve::Circle { centre, start, .. } => {
                            let r = start.length();
                            add(Point2::new(centre.u - r, centre.v - r));
                            add(Point2::new(centre.u + r, centre.v + r));
                        }
                        line => {
                            let (a, b) = ends(model, domains, &line, h);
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
/// to start there: exactly for a line along the axis, to the [`ANGLE_GRID`] for a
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
                        other => slide(other, on_angle_grid(rest)),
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
        let start = (low / ANGLE_GRID).floor() * ANGLE_GRID;
        if let Some(end) = fit_turn(model, domains, pcurves, face, start) {
            return Some(((start, end), v?));
        }
    }
    Some(((low, high), v?))
}

/// Moves every p-curve of the face that ends past `start + TAU` back by the
/// difference: a line along the axis to it, any other by an exact multiple
/// of the [`ANGLE_GRID`]. The end of the turn if every p-curve then lies in it.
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
                    other => slide(other, on_angle_grid(end - high)),
                }
            }
            let (low, high) = u_range(pcurves, h);
            fits &= start <= low && high <= end;
        }
    }
    fits.then_some(end)
}
