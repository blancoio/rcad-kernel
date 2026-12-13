//! The circles and arcs that the conversion tests share.

use geometry::{Circle, Frame, ParameterRange, Point3, Vector3};
use numeric::Tolerance;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub const EPS: f64 = f64::EPSILON;

/// A frame with every axis off the model's axes.
pub fn tilted(origin: Point3) -> Frame {
    let (z, x) = (Vector3::new(1.0, 2.0, 3.0), Vector3::new(3.0, -1.0, 0.5));
    Frame::new(origin, z, x, Tolerance::default()).unwrap()
}

pub fn arc(frame: Frame, radius: f64, start: f64, end: f64) -> Circle {
    let domain = ParameterRange::new(start, end).unwrap();
    Circle::new(frame, radius, domain, Tolerance::default()).unwrap()
}

/// Arcs of one to four pieces, near zero and near the largest angle a circle
/// takes, from a micrometre to a kilometre in radius.
pub fn standard_arcs() -> Vec<Circle> {
    let mut arcs = Vec::new();
    for start in [0.0, -0.3, 1.0, 100.3, 8185.0] {
        for length in [0.5, FRAC_PI_2, 2.0, PI, 4.0, TAU] {
            for (radius, centre) in [
                (1.0, Point3::new(0.0, 0.0, 0.0)),
                (1e-3, Point3::new(0.0, 0.0, 0.0)),
                (50.0, Point3::new(100.0, -30.0, 7.0)),
                (1e6, Point3::new(0.0, 0.0, 0.0)),
            ] {
                arcs.push(arc(tilted(centre), radius, start, start + length));
            }
        }
    }
    arcs
}

/// 201 even parameters over `domain`, with both ends.
pub fn samples(domain: ParameterRange) -> impl Iterator<Item = f64> {
    let (s, e) = (domain.start(), domain.end());
    (0..=200).map(move |i| (s + (e - s) * f64::from(i) / 200.0).min(e))
}

/// The size of the angles in `domain`, at least 1.
pub fn angle_size(domain: ParameterRange) -> f64 {
    domain.start().abs().max(domain.end().abs()).max(1.0)
}
