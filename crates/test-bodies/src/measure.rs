//! Measures a body from its own p-curves and surfaces, as an oracle for the
//! measures of `topology`. It shares no code with them, and uses shape
//! evaluation only: nothing from `intersect` or `kernel`.
//!
//! The integral of a function over a face is turned into one round its loops by
//! Green's theorem. With `F(u, v)` the integral of the function along `u` from
//! the start of the surface's domain,
//!
//! ```text
//! ∬ f du dv  =  ∮ F dv
//! ```
//!
//! about the loops, which wind anticlockwise in (u, v) about the region. Volume
//! is the flux of `(p - r) / 3` out of the faces, with `r` a vertex, and the
//! solid angle seen from `x` is the flux of `(p - x) / |p - x|³`: 4π for a point
//! inside, 0 outside, and for a point on a flat face of the boundary the part of
//! the full sphere that the solid covers about it, so 2π on a face and π on the
//! edge of a box. [`contains`] is `solid_angle > 2π`, and says nothing reliable
//! about a point on the boundary.
//!
//! Every integral is adaptive Gauss-Legendre with five points to a relative
//! error of about `1e-10`. A piece on which the integrand is linear is done by
//! the midpoint rule, which is exact for it, and so exact in floating point for
//! a box with integer corners.

use geometry::{Curve2, GeometryError, ParameterRange, Point3, Vector3};
use std::f64::consts::TAU;
use std::fmt;
use topology::{Body, Face, HalfEdge, Handle, LoopBoundary, TopologyError};

/// Why a body could not be measured.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum OracleError {
    /// A handle is not in the body.
    Topology(TopologyError),
    /// A shape could not be evaluated.
    Geometry(GeometryError),
    /// The body has no vertex to measure from.
    Empty,
    /// A derivative that was asked for is missing.
    MissingDerivative,
    /// The integrand is not finite somewhere on the face.
    NotFinite,
}

impl fmt::Display for OracleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Topology(e) => e.fmt(f),
            Self::Geometry(e) => e.fmt(f),
            Self::Empty => f.write_str("the body has no vertex"),
            Self::MissingDerivative => f.write_str("a derivative is missing"),
            Self::NotFinite => f.write_str("the integrand is not finite"),
        }
    }
}

impl std::error::Error for OracleError {}

impl From<TopologyError> for OracleError {
    fn from(e: TopologyError) -> Self {
        Self::Topology(e)
    }
}

impl From<GeometryError> for OracleError {
    fn from(e: GeometryError) -> Self {
        Self::Geometry(e)
    }
}

type Result<T> = std::result::Result<T, OracleError>;

/// Points and weights of five-point Gauss-Legendre quadrature on [-1, 1].
const GAUSS: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.906_179_845_938_664, 0.236_926_885_056_189_08),
];

/// Pieces an integral starts from. A full turn of a circle is smooth on each.
const FIRST_PIECES: u32 = 8;
/// How many times a piece may be halved: an integrand with a peak of width
/// `1e-9` of the domain is still met.
const MAX_DEPTH: u32 = 32;
/// The relative error asked of an integral, and of the inner one inside it.
/// `(outer, inner)`. Volume and area ask for the first. A solid angle is
/// compared with 4π and 0, and near the boundary its integrand has a sharp
/// peak, so it asks for less.
type Accuracy = (f64, f64);
const EXACT: Accuracy = (1e-11, 1e-13);
const SOLID_ANGLE: Accuracy = (1e-6, 1e-7);
/// What a face's loops are not asked to resolve below, of their total size.
const FLOOR: f64 = 1e-13;

fn gauss(from: f64, to: f64, f: &mut dyn FnMut(f64) -> Result<f64>) -> Result<(f64, f64)> {
    let half = (to - from) / 2.0;
    let middle = from + half;
    let (mut sum, mut absolute) = (0.0, 0.0);
    for (x, w) in GAUSS {
        let y = f(middle + half * x)?;
        if !y.is_finite() {
            return Err(OracleError::NotFinite);
        }
        sum += w * y;
        absolute += w * y.abs();
    }
    Ok((sum * half, absolute * half.abs()))
}

/// The integral of `|f|` over `[from, to]`, coarsely.
fn coarse_size(from: f64, to: f64, f: &mut dyn FnMut(f64) -> Result<f64>) -> Result<f64> {
    let step = (to - from) / f64::from(FIRST_PIECES);
    let mut size = 0.0;
    for i in 0..FIRST_PIECES {
        size += gauss(
            from + step * f64::from(i),
            from + step * f64::from(i + 1),
            f,
        )?
        .1;
    }
    Ok(size)
}

/// The integral over `[from, to]` by the first pieces alone.
fn fixed(from: f64, to: f64, f: &mut dyn FnMut(f64) -> Result<f64>) -> Result<f64> {
    let step = (to - from) / f64::from(FIRST_PIECES);
    let mut sum = 0.0;
    for i in 0..FIRST_PIECES {
        sum += gauss(
            from + step * f64::from(i),
            from + step * f64::from(i + 1),
            f,
        )?
        .0;
    }
    Ok(sum)
}

/// One integral over `[from, to]`, to `relative` of the integral of `|f|`, but
/// not to more than `ceiling`, which is what an outer integral can take, and not
/// to less than `floor`: an integrand that is only the rounding of a larger sum
/// has no smaller error to reach.
fn integrate(
    from: f64,
    to: f64,
    relative: f64,
    ceiling: f64,
    floor: f64,
    f: &mut dyn FnMut(f64) -> Result<f64>,
) -> Result<f64> {
    if from == to {
        return Ok(0.0);
    }
    let middle = from + (to - from) / 2.0;
    let whole = (to - from) * f(middle)?;
    let halves = (middle - from) * f(from + (middle - from) / 2.0)?
        + (to - middle) * f(middle + (to - middle) / 2.0)?;
    if whole == halves {
        return Ok(whole);
    }
    let step = (to - from) / f64::from(FIRST_PIECES);
    let mut scale = 0.0;
    let mut cuts = Vec::new();
    for i in 0..FIRST_PIECES {
        let (a, b) = (from + step * f64::from(i), from + step * f64::from(i + 1));
        let (value, size) = gauss(a, b, f)?;
        scale += size;
        cuts.push((a, b, value));
    }
    let tolerance = (relative * scale).min(ceiling).max(floor);
    let mut total = 0.0;
    for (a, b, whole) in cuts {
        total += refine(a, b, whole, tolerance * (b - a) / (to - from), 0, f)?;
    }
    Ok(total)
}

/// The integral over `[a, b]`, which is `whole` by one rule, halving it where
/// the halves differ from `whole` by more than `tolerance`.
fn refine(
    a: f64,
    b: f64,
    whole: f64,
    tolerance: f64,
    depth: u32,
    f: &mut dyn FnMut(f64) -> Result<f64>,
) -> Result<f64> {
    let middle = a + (b - a) / 2.0;
    let (left, left_size) = gauss(a, middle, f)?;
    let (right, right_size) = gauss(middle, b, f)?;
    // Under a few roundings of the pieces, halving them again only adds noise.
    let noise = 8.0 * f64::EPSILON * (left_size + right_size);
    if (left + right - whole).abs() <= tolerance.max(noise)
        || depth >= MAX_DEPTH
        || middle == a
        || middle == b
    {
        return Ok(left + right);
    }
    Ok(refine(a, middle, left, tolerance / 2.0, depth + 1, f)?
        + refine(middle, b, right, tolerance / 2.0, depth + 1, f)?)
}

fn clamped(x: f64, range: ParameterRange) -> f64 {
    x.clamp(range.start(), range.end())
}

/// Whether a halfedge runs the way its edge's curve does.
fn runs_with_curve(body: &Body, handle: Handle<HalfEdge>) -> Result<bool> {
    let edge = body.halfedges().get(handle)?.edge();
    Ok(body.edges().get(edge)?.halfedge() == handle)
}

fn halfedges_of(body: &Body, face: Handle<Face>) -> Result<Vec<Handle<HalfEdge>>> {
    let face = body.faces().get(face)?;
    let mut found = Vec::new();
    for lp in std::iter::once(face.outer_loop()).chain(face.inner_loops().iter().copied()) {
        let LoopBoundary::HalfEdges(first) = body.loops().get(lp)?.boundary() else {
            continue;
        };
        let mut at = first;
        loop {
            found.push(at);
            at = body.halfedges().get(at)?.next();
            if at == first {
                break;
            }
        }
    }
    Ok(found)
}

/// The integral over the region of a face, in its own (u, v), of
/// `f(S(u, v), S_u × S_v)`. The second argument is the surface's normal scaled
/// by the area element, whichever way the face's sense says the solid is.
///
/// The region is the one the face's loops say: the area is positive for a face
/// whose loops wind the way its [sense](Face::same_sense) says.
pub fn face_integral(
    body: &Body,
    face: Handle<Face>,
    f: &dyn Fn(Point3, Vector3) -> f64,
) -> Result<f64> {
    let sense = if body.faces().get(face)?.same_sense() {
        1.0
    } else {
        -1.0
    };
    weighted(body, &[(face, sense)], f, EXACT)
}

/// The integral about the loops, as they run.
fn round_loops(
    body: &Body,
    face: Handle<Face>,
    f: &dyn Fn(Point3, Vector3) -> f64,
    size: Option<f64>,
    accuracy: Accuracy,
) -> Result<f64> {
    let surface = body.faces().get(face)?.surface();
    let (us, vs) = (surface.u_domain(), surface.v_domain());
    let mut sides = Vec::new();
    for handle in halfedges_of(body, face)? {
        let way = if runs_with_curve(body, handle)? {
            1.0
        } else {
            -1.0
        };
        if let Some(pcurve) = body.halfedges().get(handle)?.pcurve() {
            sides.push((way, pcurve));
        }
    }
    let along = |pcurve: &dyn Curve2, t: f64| -> Result<f64> {
        let length = pcurve.domain().length();
        let at = pcurve.derivatives(t, 1)?;
        let velocity = at.get(1).ok_or(OracleError::MissingDerivative)?;
        let p = at.point();
        let v = clamped(p.v, vs);
        let mut inner = |u: f64| -> Result<f64> {
            let at = surface.derivatives(u, v, 1)?;
            let u_step = at.get(1, 0).ok_or(OracleError::MissingDerivative)?;
            let v_step = at.get(0, 1).ok_or(OracleError::MissingDerivative)?;
            Ok(f(at.point(), u_step.cross(v_step)))
        };
        if velocity.v == 0.0 {
            return Ok(0.0);
        }
        let end = clamped(p.u, us);
        let flow = match size {
            None => fixed(us.start(), end, &mut inner)?,
            Some(size) => {
                // What the outer integral takes of error from this one.
                let floor = FLOOR * size / (velocity.v.abs() * length);
                let ceiling = (accuracy.0 / 100.0).max(FLOOR) * size / (velocity.v.abs() * length);
                integrate(us.start(), end, accuracy.1, ceiling, floor, &mut inner)?
            }
        };
        Ok(velocity.v * flow)
    };
    let mut own = 0.0;
    if size.is_none() {
        for (_, pcurve) in &sides {
            let domain = pcurve.domain();
            own += coarse_size(domain.start(), domain.end(), &mut |t| along(*pcurve, t))?;
        }
    }
    let Some(size) = size else {
        return Ok(own);
    };
    let mut total = 0.0;
    for (way, pcurve) in &sides {
        let domain = pcurve.domain();
        let mut each = |t: f64| along(*pcurve, t);
        total += way
            * integrate(
                domain.start(),
                domain.end(),
                accuracy.0,
                f64::INFINITY,
                FLOOR * size,
                &mut each,
            )?;
    }
    Ok(total)
}

/// How large the integrals about a set of faces are, coarsely: the scale below
/// which a side's own integral is the rounding of the others.
fn size_of(
    body: &Body,
    faces: &[(Handle<Face>, f64)],
    f: &dyn Fn(Point3, Vector3) -> f64,
    accuracy: Accuracy,
) -> Result<f64> {
    let mut size = 0.0;
    for &(face, _) in faces {
        size += round_loops(body, face, f, None, accuracy)?;
    }
    Ok(size)
}

/// The integrals about the loops of each face, each times its weight, added.
fn weighted(
    body: &Body,
    faces: &[(Handle<Face>, f64)],
    f: &dyn Fn(Point3, Vector3) -> f64,
    accuracy: Accuracy,
) -> Result<f64> {
    let size = size_of(body, faces, f, accuracy)?;
    let mut total = 0.0;
    for &(face, weight) in faces {
        total += weight * round_loops(body, face, f, Some(size), accuracy)?;
    }
    Ok(total)
}

fn all_faces(body: &Body, weight: impl Fn(&Face) -> f64) -> Vec<(Handle<Face>, f64)> {
    body.faces()
        .iter()
        .map(|(handle, face)| (handle, weight(face)))
        .collect()
}

/// The flux of a field out of the solid: the sum over its faces of the
/// integral of `field(p) · n`, with `n` pointing out.
fn flux(body: &Body, field: &dyn Fn(Point3) -> Vector3, accuracy: Accuracy) -> Result<f64> {
    let faces = all_faces(body, |_| 1.0);
    weighted(body, &faces, &|p, normal| field(p).dot(normal), accuracy)
}

/// The area of the body in mm²: the integral of `|S_u × S_v|` over each face.
pub fn area(body: &Body) -> Result<f64> {
    let faces = all_faces(body, |face| if face.same_sense() { 1.0 } else { -1.0 });
    weighted(body, &faces, &|_, normal| normal.length(), EXACT)
}

/// The volume of the body in mm³, by the divergence theorem with the field
/// `p - r`, divided by 3. Negative for a body that is inside out.
pub fn volume(body: &Body) -> Result<f64> {
    let (_, vertex) = body.vertices().iter().next().ok_or(OracleError::Empty)?;
    let reference = vertex.position();
    Ok(flux(body, &|p| p - reference, EXACT)? / 3.0)
}

/// The solid angle in steradians that the body covers seen from `from`.
///
/// 4π inside and 0 outside, to about `1e-8`, for a point further from the
/// surface than `1e-9` of the body's size. On a flat face of the boundary the
/// face itself adds nothing, so the angle is the part of the sphere the rest
/// covers: 2π on a face, π on an edge of a box, π/2 at its corner. On a curved
/// face the integrand is singular at the point and the result is only about
/// right.
pub fn solid_angle(body: &Body, from: &Point3) -> Result<f64> {
    let field = |p: Point3| {
        let offset = p - *from;
        let r = offset.length();
        if r == 0.0 {
            Vector3::new(0.0, 0.0, 0.0)
        } else {
            offset * (1.0 / (r * r * r))
        }
    };
    flux(body, &field, SOLID_ANGLE)
}

/// Whether the solid angle seen from `from` is over 2π. Not reliable for a
/// point on the boundary: there it is 2π on a flat face, and rounding decides.
pub fn contains(body: &Body, from: &Point3) -> Result<bool> {
    Ok(solid_angle(body, from)? > TAU)
}
