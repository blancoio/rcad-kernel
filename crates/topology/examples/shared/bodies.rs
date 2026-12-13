//! Small bodies built with the Euler operators.
//!
//! Shared by the `make_bodies` example, which writes them as JSON, and by
//! `tests/examples.rs`, which checks that they still give the checked-in
//! fixtures.

use geometry::{
    Circle, Circle2, Curve, Curve2, Cylinder, Frame, Line, Line2, ParameterRange, Plane, Point2,
    Point3, Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::error::Error;
use std::f64::consts::TAU;
use std::sync::Arc;
use topology::{Body, Corner, EdgeGeometry, FaceGeometry, Handle, IdSource, Loop, LoopBoundary};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Builds a body.
pub type Build = fn() -> Result<Body>;

/// Each body, under the name of its file.
pub const ALL: [(&str, Build); 3] = [
    ("square_sheet", square_sheet),
    ("box", unit_box),
    ("cylinder", cylinder),
];

fn tolerance() -> Tolerance {
    Tolerance::default()
}

/// The plane through `origin` facing `normal`, with `u` along `x`, running
/// `reach` each way.
fn plane(origin: Point3, normal: Vector3, x: Vector3, reach: f64) -> Result<Arc<Plane>> {
    let frame = Frame::new(origin, normal, x, tolerance())?;
    let range = ParameterRange::new(-reach, reach)?;
    Ok(Arc::new(Plane::new(frame, range, range, tolerance())?))
}

/// The p-curve on a plane, of the line from `start` to `end`: the line from
/// `a` to `b`, where those are the ends in the plane's `(u, v)`, with the
/// line's parameter.
fn line_pcurve(start: Point3, end: Point3, a: Point2, b: Point2) -> Result<Arc<Line2>> {
    let length = (end - start).length();
    let velocity = Vector2::new((b.u - a.u) / length, (b.v - a.v) / length);
    Ok(Arc::new(Line2::new(
        a,
        velocity,
        ParameterRange::new(0.0, length)?,
    )?))
}

/// A unit square in the plane `z = 0`: one face on each side, sharing four
/// edges. The same as in docs/usage.md.
pub fn square_sheet() -> Result<Body> {
    let x = Vector3::new(1.0, 0.0, 0.0);
    let z = Vector3::new(0.0, 0.0, 1.0);
    let plane = plane(Point3::new(0.0, 0.0, 0.0), z, x, 10.0)?;
    // The plane's (u, v) is (x, y), so each side's p-curve is the line itself.
    let edge = |a: Point3, b: Point3| -> Result<EdgeGeometry> {
        let pcurve = line_pcurve(a, b, Point2::new(a.x, a.y), Point2::new(b.x, b.y))?;
        Ok(EdgeGeometry {
            curve: Arc::new(Line::between(a, b, tolerance())?),
            along: pcurve.clone(),
            against: pcurve,
        })
    };
    let c = [
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(1.0, 1.0, 0.0),
        Point3::new(0.0, 1.0, 0.0),
    ];

    let mut body = Body::new(IdSource::new());
    let face = body.make_vertex_face_shell(c[0], plane)?;
    // Three sides by MEV, each from the vertex the last one made.
    let first = body.make_edge_vertex(Corner::LoneVertex(face), c[1], edge(c[0], c[1])?)?;
    let mut last = first;
    for i in 1..3 {
        let twin = body.halfedges().get(last)?.twin();
        last = body.make_edge_vertex(Corner::Before(twin), c[i + 1], edge(c[i], c[i + 1])?)?;
    }
    // The fourth by MEF, which closes the square and makes the second face.
    let twin = body.halfedges().get(last)?.twin();
    let front = body.make_edge_face(
        Corner::Before(twin),
        Corner::Before(first),
        edge(c[3], c[0])?,
        None,
    )?;
    // The new face winds anticlockwise about +z, as its plane's normal says.
    // The old one is the back, and winds the other way, so it faces down.
    let back = body.halfedges().get(front)?.twin();
    let back = body
        .loops()
        .get(body.halfedges().get(back)?.parent_loop())?
        .face();
    body.set_face_sense(back, false)?;
    Ok(body)
}

/// One face of the unit box: the side of `axis` at 1 if `high`, else at 0.
#[derive(Clone, Copy)]
struct Side {
    axis: usize,
    high: bool,
}

fn unit(axis: usize) -> Vector3 {
    let mut v = [0.0; 3];
    v[axis] = 1.0;
    Vector3::new(v[0], v[1], v[2])
}

fn coordinate(p: Point3, axis: usize) -> f64 {
    [p.x, p.y, p.z][axis]
}

impl Side {
    fn normal(self) -> Vector3 {
        unit(self.axis) * if self.high { 1.0 } else { -1.0 }
    }

    fn centre(self) -> Point3 {
        Point3::new(0.5, 0.5, 0.5) + self.normal() * 0.5
    }

    /// Its plane, centred on it and facing out of the box.
    fn plane(self) -> Result<Arc<Plane>> {
        plane(self.centre(), self.normal(), unit((self.axis + 1) % 3), 1.0)
    }

    /// Where `p` is in the plane's `(u, v)`.
    fn uv(self, p: Point3) -> Point2 {
        let x = unit((self.axis + 1) % 3);
        let y = self.normal().cross(x);
        let offset = p - self.centre();
        Point2::new(offset.dot(x), offset.dot(y))
    }

    fn contains(self, p: Point3) -> bool {
        coordinate(p, self.axis) == if self.high { 1.0 } else { 0.0 }
    }

    /// The p-curve on this side of the line from `start` to `end`.
    fn pcurve(self, start: Point3, end: Point3) -> Result<Arc<Line2>> {
        line_pcurve(start, end, self.uv(start), self.uv(end))
    }
}

/// The side a halfedge from `from` to `to` is on: of the two sides through
/// both points, the one it runs anticlockwise round, seen from outside.
fn side_of(from: Point3, to: Point3) -> Result<Side> {
    (0..6)
        .map(|i| Side {
            axis: i / 2,
            high: i % 2 == 1,
        })
        .find(|s| {
            s.contains(from)
                && s.contains(to)
                && s.normal().cross(to - from).dot(s.centre() - from) > 0.0
        })
        .ok_or_else(|| "no side has that halfedge".into())
}

/// A box edge, each halfedge with its p-curve on its own side.
fn box_edge(from: Point3, to: Point3) -> Result<EdgeGeometry> {
    Ok(EdgeGeometry {
        curve: Arc::new(Line::between(from, to, tolerance())?),
        along: side_of(from, to)?.pcurve(from, to)?,
        against: side_of(to, from)?.pcurve(from, to)?,
    })
}

/// The corner of `bound` at `point`: the first time the loop visits it.
fn corner_at(body: &Body, bound: Handle<Loop>, point: Point3) -> Result<Corner> {
    let LoopBoundary::HalfEdges(first) = body.loops().get(bound)?.boundary() else {
        return Err("the loop has no edges".into());
    };
    let mut at = first;
    loop {
        let halfedge = body.halfedges().get(at)?;
        if body.vertices().get(halfedge.origin())?.position() == point {
            return Ok(Corner::Before(at));
        }
        at = halfedge.next();
        if at == first {
            return Err("the loop does not visit that point".into());
        }
    }
}

/// MEF from `from` to `to` in `bound`, putting the new face on the side the
/// new edge's first halfedge is on. The halfedges that move to it, from `to`
/// round to `from`, get p-curves on that side's plane.
fn cut(body: &mut Body, bound: Handle<Loop>, from: Point3, to: Point3) -> Result<()> {
    let side = side_of(from, to)?;
    let (start, end) = (corner_at(body, bound, from)?, corner_at(body, bound, to)?);
    let (Corner::Before(stop), Corner::Before(mut at)) = (start, end) else {
        return Err("a box corner is never a lone vertex".into());
    };
    let mut pcurves: Vec<Arc<dyn Curve2 + Send + Sync>> = Vec::new();
    while at != stop {
        let halfedge = body.halfedges().get(at)?;
        // A p-curve runs the way its edge's curve does, whichever way its
        // halfedge goes.
        let edge = body.edges().get(halfedge.edge())?;
        let along = body.halfedges().get(edge.halfedge())?;
        let back = body.halfedges().get(along.twin())?;
        let a = body.vertices().get(along.origin())?.position();
        let b = body.vertices().get(back.origin())?.position();
        pcurves.push(side.pcurve(a, b)?);
        at = halfedge.next();
    }
    let face = FaceGeometry {
        surface: side.plane()?,
        pcurves,
    };
    body.make_edge_face(start, end, box_edge(from, to)?, Some(face))?;
    Ok(())
}

/// The unit box from the origin to (1, 1, 1), as tests/box.rs builds it.
///
/// Corners 0 to 3 go anticlockwise round the bottom, seen from above, and
/// corner `i + 4` is above corner `i`. Three bottom edges and a fourth cut
/// off the bottom face; four vertical edges rise from it; four top edges cut
/// off one side face each. What is left is the top, the first face made.
pub fn unit_box() -> Result<Body> {
    let c = |i: usize| {
        let x = matches!(i % 4, 1 | 2);
        let y = matches!(i % 4, 2 | 3);
        let on = |b: bool| if b { 1.0 } else { 0.0 };
        Point3::new(on(x), on(y), on(i >= 4))
    };
    let top = Side {
        axis: 2,
        high: true,
    };
    let mut body = Body::new(IdSource::new());
    let rest = body.make_vertex_face_shell(c(0), top.plane()?)?;

    let mut at = Corner::LoneVertex(rest);
    for i in 0..3 {
        let made = body.make_edge_vertex(at, c(i + 1), box_edge(c(i), c(i + 1))?)?;
        at = Corner::Before(body.halfedges().get(made)?.twin());
    }
    cut(&mut body, rest, c(0), c(3))?;
    for i in 0..4 {
        let at = corner_at(&body, rest, c(i))?;
        body.make_edge_vertex(at, c(i + 4), box_edge(c(i), c(i + 4))?)?;
    }
    for i in 0..4 {
        cut(&mut body, rest, c((i + 1) % 4 + 4), c(i + 4))?;
    }
    Ok(body)
}

/// A cylinder of radius 1 and height 2 standing on the origin, as
/// tests/cylinder.rs builds it: a side, two caps, two rims and a seam.
///
/// The first face is the side, bounded by a lone vertex at the bottom of the
/// seam. A closed edge round that vertex cuts off the bottom cap, the seam
/// climbs to the top, and a closed edge there cuts off the top cap.
pub fn cylinder() -> Result<Body> {
    let (radius, height) = (1.0, 2.0);
    let t = tolerance();
    let origin = Point3::new(0.0, 0.0, 0.0);
    let x = Vector3::new(1.0, 0.0, 0.0);
    let up = Vector3::new(0.0, 0.0, 1.0);
    let top_centre = origin + up * height;
    let turn = ParameterRange::FULL_TURN;

    // The side: u goes round from the seam, v up from the base.
    let frame = Frame::new(origin, up, x, t)?;
    let side_surface = Cylinder::new(frame, radius, turn, ParameterRange::new(0.0, height)?, t)?;

    // A cap: a plane facing out, and the circle round it, anticlockwise about
    // that normal. On the cap, that circle starts at (radius, 0). On the side,
    // the top rim runs with u and the bottom one against it.
    let cap = |top: bool| -> Result<(FaceGeometry, EdgeGeometry)> {
        let (centre, normal) = if top {
            (top_centre, up)
        } else {
            (origin, up * -1.0)
        };
        let surface: Arc<dyn Surface + Send + Sync> = plane(centre, normal, x, 2.0 * radius)?;
        let frame = Frame::new(centre, normal, x, t)?;
        let ccw = Winding::CounterClockwise;
        let on_cap = Circle2::new(Point2::new(0.0, 0.0), Vector2::new(radius, 0.0), ccw, turn)?;
        let on_side = if top {
            Line2::new(Point2::new(0.0, height), Vector2::new(1.0, 0.0), turn)?
        } else {
            Line2::new(Point2::new(TAU, 0.0), Vector2::new(-1.0, 0.0), turn)?
        };
        let face = FaceGeometry {
            surface,
            pcurves: Vec::new(),
        };
        let rim = EdgeGeometry {
            curve: Arc::new(Circle::new(frame, radius, turn, t)?),
            along: Arc::new(on_cap),
            against: Arc::new(on_side),
        };
        Ok((face, rim))
    };

    // The seam runs up. Going up, the side is on its left at u = 2π; coming
    // down, at u = 0.
    let bottom = origin + x * radius;
    let top = bottom + up * height;
    let seam = Line::between(bottom, top, t)?;
    let seam_pcurve = |u: f64| -> Result<Arc<Line2>> {
        let line = Line2::new(Point2::new(u, 0.0), Vector2::new(0.0, 1.0), seam.domain())?;
        Ok(Arc::new(line))
    };
    let seam_edge = EdgeGeometry {
        along: seam_pcurve(TAU)?,
        against: seam_pcurve(0.0)?,
        curve: Arc::new(seam),
    };

    let mut body = Body::new(IdSource::new());
    let side = body.make_vertex_face_shell(bottom, Arc::new(side_surface))?;
    let lone = Corner::LoneVertex(side);
    let (face, rim) = cap(false)?;
    let base = body.make_edge_face(lone, lone, rim, Some(face))?;
    // The side's halfedge of the base rim starts at the bottom of the seam.
    let base_twin = body.halfedges().get(base)?.twin();
    let rising = body.make_edge_vertex(Corner::Before(base_twin), top, seam_edge)?;
    let at_top = Corner::Before(body.halfedges().get(rising)?.twin());
    let (face, rim) = cap(true)?;
    body.make_edge_face(at_top, at_top, rim, Some(face))?;
    Ok(body)
}
