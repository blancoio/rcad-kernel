//! Measures a body from its own curves and surfaces, knowing nothing about how
//! it was built.

use geometry::{ParameterRange, Point3, Vector3};
use topology::{Body, Face, HalfEdge, Handle};

/// Points and weights of five-point Gauss-Legendre quadrature on [-1, 1].
const GAUSS: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.906_179_845_938_664, 0.236_926_885_056_189_08),
];

/// Intervals each integral is cut into. With five points each, a full turn is
/// integrated to rounding.
const PIECES: u32 = 16;

fn integrate(from: f64, to: f64, f: impl Fn(f64) -> f64) -> f64 {
    let half = (to - from) / (2.0 * f64::from(PIECES));
    (0..PIECES)
        .flat_map(|i| {
            let middle = from + half * f64::from(2 * i + 1);
            GAUSS.map(|(x, w)| (middle + half * x, w))
        })
        .map(|(x, w)| w * half * f(x))
        .sum()
}

fn clamped(x: f64, range: ParameterRange) -> f64 {
    x.clamp(range.start(), range.end())
}

fn face_of(body: &Body, halfedge: &HalfEdge) -> Handle<Face> {
    body.loops()
        .get(halfedge.parent_loop().unwrap())
        .unwrap()
        .face()
}

/// Whether a halfedge runs the way its edge's curve does.
fn is_forward(body: &Body, handle: Handle<HalfEdge>) -> bool {
    let edge = body.halfedges().get(handle).unwrap().edge();
    body.edges().get(edge).unwrap().halfedge() == handle
}

/// The area and volume the body's faces enclose.
///
/// The volume is the flux of `(p - reference) / 3` out of the faces, by the
/// divergence theorem. Each face's integral over its region of `(u, v)` is
/// turned into one round its loops by Green's theorem. So a loop that winds the
/// wrong way, a p-curve in the wrong place or a wrong `same_sense` changes the
/// answer, and a body that is inside out has a negative volume.
pub fn area_and_volume(body: &Body) -> (f64, f64) {
    // Near the body, so that little is lost when it is far from the origin.
    let (_, vertex) = body.vertices().iter().next().unwrap();
    let reference = vertex.position();
    let (mut area, mut volume) = (0.0, 0.0);
    for (handle, halfedge) in body.halfedges().iter() {
        let face = body.faces().get(face_of(body, halfedge)).unwrap();
        let surface = face.surface();
        let (us, vs) = (surface.u_domain(), surface.v_domain());
        let way = if is_forward(body, handle) { 1.0 } else { -1.0 };
        let sense = if face.same_sense() { 1.0 } else { -1.0 };

        let pcurve = halfedge.pcurve().unwrap();
        let domain = pcurve.domain();
        let round = |f: &dyn Fn(Point3, Vector3) -> f64| {
            way * integrate(domain.start(), domain.end(), |t| {
                let at = pcurve.derivatives(t, 1).unwrap();
                let (p, velocity) = (at.point(), at.get(1).unwrap());
                let v = clamped(p.v, vs);
                let inner = integrate(us.start(), clamped(p.u, us), |u| {
                    let at = surface.derivatives(u, v, 1).unwrap();
                    f(
                        at.point(),
                        at.get(1, 0).unwrap().cross(at.get(0, 1).unwrap()),
                    )
                });
                velocity.v * inner
            })
        };
        area += sense * round(&|_, normal| normal.length());
        // The loops run anticlockwise about the outward normal, so the sense
        // cancels.
        volume += round(&|p, normal| (p - reference).dot(normal)) / 3.0;
    }
    (area, volume)
}

/// The largest distance in mm between things that should meet: a surface at a
/// p-curve and the edge's curve, a vertex and its edge's end, and on each
/// surface the ends of one p-curve and the next.
pub fn largest_gap(body: &Body) -> f64 {
    let mut largest: f64 = 0.0;
    for (handle, halfedge) in body.halfedges().iter() {
        let face = body.faces().get(face_of(body, halfedge)).unwrap();
        let surface = face.surface();
        let curve = body.edges().get(halfedge.edge()).unwrap().curve();
        let pcurve = halfedge.pcurve().unwrap();
        let domain = curve.domain();
        assert_eq!(pcurve.domain(), domain);
        for i in 0..=8 {
            let t = clamped(
                domain.start() + domain.length() * f64::from(i) / 8.0,
                domain,
            );
            let p = pcurve.evaluate(t).unwrap();
            let on_surface = surface
                .evaluate(
                    clamped(p.u, surface.u_domain()),
                    clamped(p.v, surface.v_domain()),
                )
                .unwrap();
            largest = largest.max((on_surface - curve.evaluate(t).unwrap()).length());
        }

        let ends = |h: Handle<HalfEdge>| {
            let range = body.halfedges().get(h).unwrap().pcurve().unwrap().domain();
            match is_forward(body, h) {
                true => (range.start(), range.end()),
                false => (range.end(), range.start()),
            }
        };
        let (start, end) = ends(handle);
        let origin = body.vertices().get(halfedge.origin()).unwrap().position();
        largest = largest.max((curve.evaluate(start).unwrap() - origin).length());

        let next = body.halfedges().get(halfedge.next()).unwrap();
        let here = pcurve.evaluate(end).unwrap();
        let there = next
            .pcurve()
            .unwrap()
            .evaluate(ends(halfedge.next()).0)
            .unwrap();
        // How far a step in u and in v moves on the surface.
        let at = surface.derivatives(
            clamped(here.u, surface.u_domain()),
            clamped(here.v, surface.v_domain()),
            1,
        );
        let at = at.unwrap();
        let (du, dv) = (there.u - here.u, there.v - here.v);
        largest = largest
            .max(at.get(1, 0).unwrap().length() * du.abs())
            .max(at.get(0, 1).unwrap().length() * dv.abs());
    }
    largest
}
