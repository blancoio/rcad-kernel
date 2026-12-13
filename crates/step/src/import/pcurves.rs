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
    Circle, ClosedFormPcurve, Cylinder, Frame, GeometryError, Line, Line2, LoopPcurve,
    ParameterRange, PcurveError, Plane, Point2, Point3, SeamError, Vector2, Vector3, Winding,
    closed_form_pcurve, on_angle_grid, place_loops,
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
    for (index, shape) in surfaces.iter().enumerate() {
        let domain = match shape {
            Surface::Plane(frame) => plane_domain(model, &edge_domains, &pcurves, frame, index),
            Surface::Cylinder { frame, .. } => cylinder_domain(
                model,
                &edge_domains,
                &mut pcurves,
                sheets[index].as_ref(),
                frame,
                tolerance,
                index,
            )?,
        };
        let widen = |(a, b): (f64, f64)| (a - tolerance.linear(), b + tolerance.linear());
        surface_domains.push(match shape {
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

/// Places the p-curves of a face on a cylinder with [`place_loops`], which
/// moves them round the cylinder by whole turns, and returns the range of `u`
/// and `v` they cover. The cylinder is `sheet`, with its `frame`.
fn cylinder_domain(
    model: &Model,
    domains: &[(f64, f64)],
    pcurves: &mut [Pcurve],
    sheet: &dyn geometry::Surface,
    frame: &Frame,
    tolerance: Tolerance,
    face: usize,
) -> Result<SurfaceDomain, ImportError> {
    let the_face = &model.faces[face];
    let geometry_error = |error| ImportError::Geometry {
        keyword: surface_keyword(&the_face.surface).to_string(),
        instance: the_face.surface_instance,
        error,
    };
    let malformed = |detail: &str| ImportError::Malformed {
        keyword: the_face.tag.keyword.clone(),
        instance: the_face.tag.instance,
        detail: detail.to_string(),
    };
    let mut loops = Vec::new();
    let mut lone = Vec::new();
    for boundary in face_loops(model, face) {
        match boundary {
            Boundary::Vertex(vertex) => {
                let offset = model.vertices[*vertex].position - frame.origin();
                lone.push(Point2::new(
                    angle(frame, offset),
                    offset.dot(frame.z_axis()),
                ));
            }
            Boundary::HalfEdges(halfedges) => {
                let mut line = Vec::new();
                for &h in halfedges {
                    let Pcurve::Line { origin, velocity } = pcurves[h] else {
                        return Err(malformed("a p-curve on a cylinder must be a line"));
                    };
                    let (t0, t1) = domains[model.halfedges[h].edge];
                    line.push(LoopPcurve {
                        pcurve: Line2::new(
                            origin,
                            velocity,
                            ParameterRange::new(t0, t1).map_err(geometry_error)?,
                        )
                        .map_err(geometry_error)?,
                        forwards: model.halfedges[h].forwards,
                    });
                }
                loops.push(line);
            }
        }
    }
    let range = place_loops(sheet, &mut loops, &mut lone, tolerance).map_err(|e| match e {
        SeamError::Geometry(error) => geometry_error(error),
        SeamError::NoEdges => malformed("a face on a cylinder must have edges"),
        // A cylinder is periodic.
        SeamError::NotPeriodic => malformed("a cylinder must be periodic"),
    })?;
    let placed = face_loops(model, face).filter_map(|b| match b {
        Boundary::HalfEdges(halfedges) => Some(halfedges),
        Boundary::Vertex(_) => None,
    });
    for (halfedges, line) in placed.zip(&loops) {
        for (&h, l) in halfedges.iter().zip(line) {
            pcurves[h] = Pcurve::Line {
                origin: l.pcurve.origin(),
                velocity: l.pcurve.velocity(),
            };
        }
    }
    Ok(range)
}
