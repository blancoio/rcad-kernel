//! From a body's local axes to the model.

use crate::{BodyError, MAX_MM};
use geometry::{
    Circle, Circle2, Curve, Curve2, Frame, Line, Line2, ParameterRange, Plane, Point2, Point3,
    Surface, Vector2, Vector3, Winding,
};
use numeric::Tolerance;
use std::sync::Arc;

pub type SharedCurve = Arc<dyn Curve + Send + Sync>;
pub type SharedCurve2 = Arc<dyn Curve2 + Send + Sync>;
pub type SharedSurface = Arc<dyn Surface + Send + Sync>;

/// A point in local axes.
pub type Local = [f64; 3];

/// Fails unless `value` is from the linear tolerance to [`MAX_MM`].
pub fn check_size(what: &'static str, value: f64, tolerance: Tolerance) -> Result<(), BodyError> {
    // False for NaN. `>=` because `is_zero` is strict: a length that is exactly
    // the tolerance is not zero.
    if (tolerance.linear()..=MAX_MM).contains(&value) {
        Ok(())
    } else {
        Err(BodyError::Size { what, value })
    }
}

/// A placement, with the tolerance everything in it is made with.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    frame: &'a Frame,
    pub tolerance: Tolerance,
}

impl<'a> Place<'a> {
    pub fn new(frame: &'a Frame, tolerance: Tolerance) -> Result<Self, BodyError> {
        let origin = frame.origin();
        if [origin.x, origin.y, origin.z]
            .iter()
            .any(|c| c.abs() > MAX_MM)
        {
            return Err(BodyError::TooFar { origin });
        }
        Ok(Self { frame, tolerance })
    }

    /// A local axis: 0, 1 and 2 are x, y and z.
    pub fn axis(&self, axis: usize) -> Vector3 {
        match axis {
            0 => self.frame.x_axis(),
            1 => self.frame.y_axis(),
            _ => self.frame.z_axis(),
        }
    }

    pub fn point(&self, [x, y, z]: Local) -> Point3 {
        self.frame.origin() + (self.axis(0) * x + self.axis(1) * y + self.axis(2) * z)
    }

    /// The line from `from` to `to`, whose parameter runs from 0 to their
    /// distance in local axes.
    pub fn line(&self, from: Local, to: Local) -> Result<Line, BodyError> {
        let [x, y, z] = [0, 1, 2].map(|i| to[i] - from[i]);
        self.run(from, to, (x * x + y * y + z * z).sqrt())
    }

    /// The line from `from` towards `to`, whose parameter runs from 0 to
    /// `length`.
    ///
    /// The length is the one the body is described with, not the distance
    /// between the placed ends, which rounding makes a little different. A
    /// p-curve of that length in a face's (u, v) then ends exactly where the
    /// next one starts.
    ///
    /// Fails, as a line between the placed ends does, if rounding has put them
    /// within the tolerance of each other.
    pub fn run(&self, from: Local, to: Local, length: f64) -> Result<Line, BodyError> {
        let [x, y, z] = [0, 1, 2].map(|i| to[i] - from[i]);
        let start = Line::between(self.point(from), self.point(to), self.tolerance)?.origin();
        Ok(Line::new(
            start,
            self.axis(0) * x + self.axis(1) * y + self.axis(2) * z,
            ParameterRange::new(0.0, length)?,
            self.tolerance,
        )?)
    }
}

/// A flat face, square to a local axis and facing out of the body.
#[derive(Clone, Copy)]
pub struct Flat {
    /// The axis its normal is along.
    pub axis: usize,
    /// Whether its normal is the way that axis runs, or the other way.
    pub up: bool,
    /// Where the plane's `(0, 0)` is.
    pub centre: Local,
    /// How far the plane's `u` and `v` run each way from there.
    pub reach: [f64; 2],
}

impl Flat {
    fn sign(&self) -> f64 {
        if self.up { 1.0 } else { -1.0 }
    }

    /// At the centre, with z along the normal. x is along the axis after the
    /// normal's, so y is along the one after that, backwards if the normal is.
    pub fn frame(&self, place: &Place) -> Result<Frame, BodyError> {
        Ok(Frame::new(
            place.point(self.centre),
            place.axis(self.axis) * self.sign(),
            place.axis((self.axis + 1) % 3),
            place.tolerance,
        )?)
    }

    pub fn surface(&self, place: &Place) -> Result<SharedSurface, BodyError> {
        let [u, v] = self.reach;
        Ok(Arc::new(Plane::new(
            self.frame(place)?,
            ParameterRange::new(-u, u)?,
            ParameterRange::new(-v, v)?,
            place.tolerance,
        )?))
    }

    /// Where `p` is in the plane.
    pub fn uv(&self, p: Local) -> Point2 {
        let offset = |axis: usize| p[axis % 3] - self.centre[axis % 3];
        Point2::new(offset(self.axis + 1), self.sign() * offset(self.axis + 2))
    }

    /// The p-curve of a line from `from` to `to`, with the line's own
    /// parameter.
    pub fn pcurve(
        &self,
        from: Local,
        to: Local,
        parameter: ParameterRange,
    ) -> Result<SharedCurve2, BodyError> {
        let (a, b, length) = (self.uv(from), self.uv(to), parameter.length());
        let velocity = Vector2::new((b.u - a.u) / length, (b.v - a.v) / length);
        straight(a, velocity, parameter)
    }

    /// The circle about the centre, anticlockwise seen from outside, starting
    /// on the plane's x axis; and its p-curve.
    pub fn circle(
        &self,
        place: &Place,
        radius: f64,
    ) -> Result<(SharedCurve, SharedCurve2), BodyError> {
        let turn = ParameterRange::FULL_TURN;
        let circle = Circle::new(self.frame(place)?, radius, turn, place.tolerance)?;
        let (centre, start) = (Point2::new(0.0, 0.0), Vector2::new(radius, 0.0));
        let pcurve = Circle2::new(centre, start, Winding::CounterClockwise, turn)?;
        Ok((Arc::new(circle), Arc::new(pcurve)))
    }
}

/// The p-curve that starts at `origin` when the parameter is 0.
pub fn straight(
    origin: Point2,
    velocity: Vector2,
    parameter: ParameterRange,
) -> Result<SharedCurve2, BodyError> {
    Ok(Arc::new(Line2::new(origin, velocity, parameter)?))
}
