//! Gaps a file may have and the kernel would not: a vertex away from the
//! curve it bounds, and an edge's curve away from a surface of a face it
//! bounds. Each is accepted when strictly under the import tolerance, as
//! coincidence is, and refused at or over it.
//!
//! The vertex test is exact on the coordinates: the vertex against the point
//! where the curve is trimmed for it, as `validate()` decides coincidence.
//! The curve-on-surface test is in `f64`, as tolerant modelling: the farthest
//! the curve's trimmed part can be from the surface, bounded in closed form.

use super::model::Model;
use super::pcurves::{Curve, Derived, Surface};
use crate::ImportError;
use geometry::{Point3, Vector3};
use numeric::Tolerance;

/// What the gaps of an accepted body come to: the tolerance each vertex and
/// each edge needs, when it is over the kernel's own, and `None` when the
/// entity is as tight as the kernel is.
pub(crate) struct Measured {
    /// For each vertex of the model.
    pub vertices: Vec<Option<f64>>,
    /// For each edge of the model.
    pub edges: Vec<Option<f64>>,
}

/// The smallest `f64` `s` at which `a` coincides with `b`, as `validate()`
/// decides it, given that they coincide at `limit`, or `None` if that is at
/// most the kernel's linear tolerance. Coincidence only gains with `s`, so
/// the bits between the kernel's value and `limit` are bisected.
fn needed(a: Point3, b: Point3, limit: Tolerance) -> Option<f64> {
    let kernel = Tolerance::default();
    if a.coincides_with(b, kernel) {
        return None;
    }
    let at = |s: f64| {
        Tolerance::new(s, limit.angular()).is_ok_and(|tolerance| a.coincides_with(b, tolerance))
    };
    let (mut apart, mut together) = (kernel.linear().to_bits(), limit.linear().to_bits());
    while together.saturating_sub(apart) > 1 {
        let mid = apart + (together - apart) / 2;
        if at(f64::from_bits(mid)) {
            together = mid;
        } else {
            apart = mid;
        }
    }
    Some(f64::from_bits(together))
}

/// The larger of two optional values, `None` being the smallest.
fn larger(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// The point of `curve` at parameter `t`, computed as `Line` and `Circle`
/// compute it.
fn point_at(curve: &Curve, t: f64) -> Point3 {
    match curve {
        Curve::Line { origin, direction } => *origin + *direction * t,
        Curve::Circle { frame, radius } => {
            let (sin, cos) = t.sin_cos();
            let radial = frame.x_axis() * cos + frame.y_axis() * sin;
            frame.origin() + radial * *radius
        }
        // `t` is in the domain, where it can only overflow. A point that is
        // not finite coincides with nothing, so the gap is refused.
        Curve::Spline(spline) => {
            spline
                .point_at(t)
                .unwrap_or(Point3::new(f64::NAN, f64::NAN, f64::NAN))
        }
    }
}

/// The part of `v` square to the unit vector `axis`.
fn across(v: Vector3, axis: Vector3) -> Vector3 {
    v - axis * v.dot(axis)
}

/// The farthest the part of `curve` between `t0` and `t1` can be from
/// `surface`: exact for a line on a plane, an upper bound otherwise.
fn distance(curve: &Curve, (t0, t1): (f64, f64), surface: &Surface) -> f64 {
    match (curve, surface) {
        // The control points hold the curve, and the plane's distance is
        // linear in them, so the farthest control point bounds the curve.
        (Curve::Spline(spline), Surface::Plane(p)) => spline
            .control_points()
            .iter()
            .map(|&c| (c - p.origin()).dot(p.z_axis()).abs())
            .fold(0.0, f64::max),
        // A spline is read on a plane only; see `derive`.
        (Curve::Spline(_), Surface::Cylinder { .. }) => f64::INFINITY,
        // Distance to a plane changes linearly along a line, so it is
        // largest at an end.
        (Curve::Line { .. }, Surface::Plane(p)) => {
            let height = |t| (point_at(curve, t) - p.origin()).dot(p.z_axis()).abs();
            height(t0).max(height(t1))
        }
        // The centre's height, plus the most the circle rises out of the
        // plane: its radius times the sine of its tilt.
        (Curve::Circle { frame, radius }, Surface::Plane(p)) => {
            let centre = (frame.origin() - p.origin()).dot(p.z_axis()).abs();
            centre + radius * p.z_axis().cross(frame.z_axis()).length()
        }
        // Each end's distance from the axis against the radius, and how far
        // the line moves across the axis between its ends: a line that does
        // not run along the axis leaves the cylinder between them.
        (Curve::Line { .. }, Surface::Cylinder { frame, radius }) => {
            let (a, b) = (point_at(curve, t0), point_at(curve, t1));
            let off =
                |p: Point3| (across(p - frame.origin(), frame.z_axis()).length() - radius).abs();
            let drift = across(b - a, frame.z_axis()).length();
            off(a).max(off(b)).max(drift)
        }
        // The centre's distance from the axis, the difference in radius, and
        // the most a tilt moves the circle across the axis.
        (
            Curve::Circle {
                frame: c,
                radius: r,
            },
            Surface::Cylinder { frame, radius },
        ) => {
            across(c.origin() - frame.origin(), frame.z_axis()).length()
                + (r - radius).abs()
                + r * frame.z_axis().cross(c.z_axis()).length()
        }
    }
}

pub(crate) fn check(
    model: &Model,
    derived: &Derived,
    tolerance: Tolerance,
) -> Result<Measured, ImportError> {
    let mut vertices = vec![None; model.vertices.len()];
    for (i, edge) in model.edges.iter().enumerate() {
        let curve = &derived.curves[i];
        let (t0, t1) = derived.edge_domains[i];
        for (vertex, t) in [(edge.curve_start, t0), (edge.curve_end, t1)] {
            let position = model.vertices[vertex].position;
            if !position.coincides_with(point_at(curve, t), tolerance) {
                return Err(ImportError::VertexOffCurve {
                    vertex: model.vertices[vertex].tag.instance,
                    edge: edge.tag.instance,
                });
            }
            vertices[vertex] = larger(
                vertices[vertex],
                needed(position, point_at(curve, t), tolerance),
            );
        }
    }
    let kernel = Tolerance::default();
    let mut edges = vec![0.0_f64; model.edges.len()];
    for (i, h) in model.halfedges.iter().enumerate() {
        let face = model.loops[h.parent_loop].face;
        let gap = distance(
            &derived.curves[h.edge],
            derived.edge_domains[h.edge],
            &derived.surfaces[face],
        );
        // NaN is not under the tolerance, so it is a gap too.
        if !tolerance.is_zero(gap) {
            return Err(ImportError::CurveOffSurface {
                edge: model.edges[h.edge].tag.instance,
                face: model.faces[face].tag.instance,
            });
        }
        // The p-curve's move round a cylinder counts too: the surface at the
        // p-curve is that far from where the closed form put it.
        edges[h.edge] = edges[h.edge].max(gap + derived.slides[i]);
    }
    Ok(Measured {
        vertices,
        edges: edges
            .into_iter()
            .map(|m| (!kernel.is_zero(m)).then(|| m.next_up()))
            .collect(),
    })
}
