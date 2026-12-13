use crate::place::{
    Flat, Local, Place, SharedCurve, SharedCurve2, SharedSurface, check_size, straight,
};
use crate::prism::{self, Edge, Face, Prism};
use crate::{BodyError, Facts, TestBody};
use geometry::{
    Circle, Circle2, Cylinder, Frame, ParameterRange, Point2, Point3, Vector2, Winding,
};
use numeric::Tolerance;
use std::f64::consts::PI;
use std::sync::Arc;

/// The half of a [`cylinder`](crate::cylinder) on the side of local y > 0,
/// with a flat side on y = 0. It has no seam.
///
/// Fails with [`BodyError::Size`] for a size out of range and
/// [`BodyError::TooFar`] for a placement too far away.
pub fn half_cylinder(
    radius: f64,
    height: f64,
    placement: &Frame,
    tolerance: Tolerance,
) -> Result<TestBody, BodyError> {
    let place = Place::new(placement, tolerance)?;
    check_size("radius", radius, tolerance)?;
    check_size("height", height, tolerance)?;
    let half = HalfCylinder {
        radius,
        height,
        placement,
        place,
        half_turn: ParameterRange::new(0.0, PI)?,
    };
    let (body, _) = prism::build(&half)?;
    let facts = Facts {
        vertices: 4,
        edges: 6,
        faces: 4,
        loops: 4,
        genus: 0,
        area: PI * radius * (height + radius) + 2.0 * radius * height,
        volume: PI * radius * radius * height / 2.0,
    };
    Ok(TestBody { body, facts })
}

/// A prism with two corners: 0 at +x and 1 at -x. Side 0 is the curved one, and
/// side 1 the flat one.
struct HalfCylinder<'a> {
    radius: f64,
    height: f64,
    placement: &'a Frame,
    place: Place<'a>,
    half_turn: ParameterRange,
}

impl HalfCylinder<'_> {
    fn local(&self, corner: usize, top: bool) -> Local {
        let x = if corner == 0 {
            self.radius
        } else {
            -self.radius
        };
        [x, 0.0, if top { self.height } else { 0.0 }]
    }

    /// The ends of a straight edge, in the order it runs.
    fn ends(&self, edge: Edge) -> [Local; 2] {
        match edge {
            // Both edges of the flat side run from corner 0 to corner 1.
            Edge::Bottom(_) => [self.local(0, false), self.local(1, false)],
            Edge::Top(_) => [self.local(0, true), self.local(1, true)],
            Edge::Upright(i) => [self.local(i, false), self.local(i, true)],
        }
    }

    /// The plane of any face but the curved side.
    fn flat(&self, face: Face) -> Flat {
        let (r, h) = (self.radius, self.height);
        let (axis, up, z, reach) = match face {
            Face::Bottom => (2, false, 0.0, [2.0 * r, 2.0 * r]),
            Face::Top => (2, true, h, [2.0 * r, 2.0 * r]),
            // Facing -y, with u along z and v along x.
            Face::Side(_) => (1, false, h / 2.0, [h, 2.0 * r]),
        };
        Flat {
            axis,
            up,
            centre: [0.0, 0.0, z],
            reach,
        }
    }
}

impl Prism for HalfCylinder<'_> {
    const CORNERS: usize = 2;

    fn point(&self, corner: usize, top: bool) -> Point3 {
        self.place.point(self.local(corner, top))
    }

    fn surface(&self, face: Face) -> Result<SharedSurface, BodyError> {
        if face != Face::Side(0) {
            return self.flat(face).surface(&self.place);
        }
        Ok(Arc::new(Cylinder::new(
            *self.placement,
            self.radius,
            self.half_turn,
            ParameterRange::new(0.0, self.height)?,
            self.place.tolerance,
        )?))
    }

    fn curve(&self, edge: Edge) -> Result<SharedCurve, BodyError> {
        // The bottom arc goes from +x to -x, anticlockwise about +z. The top one
        // goes back: anticlockwise about -z, from -x.
        let (z, way) = match edge {
            Edge::Bottom(0) => (0.0, 1.0),
            Edge::Top(0) => (self.height, -1.0),
            _ => {
                let [from, to] = self.ends(edge);
                return Ok(Arc::new(self.place.line(from, to)?));
            }
        };
        let frame = Frame::new(
            self.place.point([0.0, 0.0, z]),
            self.place.axis(2) * way,
            self.place.axis(0) * way,
            self.place.tolerance,
        )?;
        let (radius, tolerance) = (self.radius, self.place.tolerance);
        Ok(Arc::new(Circle::new(
            frame,
            radius,
            self.half_turn,
            tolerance,
        )?))
    }

    fn pcurve(&self, edge: Edge, face: Face) -> Result<SharedCurve2, BodyError> {
        let parameter = self.curve(edge)?.domain();
        // On the curved side, u is the angle from +x and v the height.
        let on_side = |u: f64, v: f64, velocity: [f64; 2]| {
            let [du, dv] = velocity;
            straight(Point2::new(u, v), Vector2::new(du, dv), parameter)
        };
        match (edge, face) {
            (Edge::Bottom(0), Face::Side(0)) => on_side(0.0, 0.0, [1.0, 0.0]),
            (Edge::Top(0), Face::Side(0)) => on_side(PI, self.height, [-1.0, 0.0]),
            (Edge::Upright(0), Face::Side(0)) => on_side(0.0, 0.0, [0.0, 1.0]),
            (Edge::Upright(_), Face::Side(0)) => on_side(PI, 0.0, [0.0, 1.0]),
            // Seen from outside, each end has its arc the other way round.
            (Edge::Bottom(0) | Edge::Top(0), _) => {
                let start = if face == Face::Top {
                    -self.radius
                } else {
                    self.radius
                };
                Ok(Arc::new(Circle2::new(
                    Point2::new(0.0, 0.0),
                    Vector2::new(start, 0.0),
                    Winding::Clockwise,
                    parameter,
                )?))
            }
            _ => {
                let [from, to] = self.ends(edge);
                self.flat(face).pcurve(from, to, parameter)
            }
        }
    }
}
