//! A line with a cylinder. Seen along the axis the line is a straight line
//! at speed `s` past a circle: its distance from the axis is
//! `hypot(s (t - t0), m)`, with `m` its closest approach to the axis.

use super::{Found, Root, finite, within};
use crate::{Contact, IntersectError};
use geometry::{Curve, Cylinder, Line, Vector3};
use numeric::Tolerance;

pub(super) fn line<'a>(
    line: &'a Line,
    cylinder: &'a Cylinder,
    tolerance: Tolerance,
) -> Result<Found<'a>, IntersectError> {
    let (frame, radius) = (cylinder.frame(), cylinder.radius());
    let axis = frame.z_axis();
    let start = line.origin() - frame.origin();
    let from_axis = axis.cross(start.cross(axis));
    let across = axis.cross(line.direction().cross(axis));
    let speed = across.length();
    let domain = line.domain();
    let distance = move |t: f64| (from_axis + across * t).length();
    finite(distance(domain.start()))?;
    finite(distance(domain.end()))?;
    let mut roots = Vec::new();
    let (mut foot, mut closest) = (f64::NAN, distance(domain.start()));
    if speed > 0.0 {
        let unit = Vector3::new(across.x / speed, across.y / speed, across.z / speed);
        foot = -from_axis.dot(unit) / speed;
        closest = unit.cross(from_axis).length();
    }
    let reach = radius - closest;
    let touch = within(foot, foot.abs(), domain).filter(|_| tolerance.is_zero(reach));
    if let (true, Some(parameter)) = (speed > 0.0, touch) {
        let contact = Contact::Tangent;
        roots.push(Root { parameter, contact });
    } else if speed > 0.0 && reach > 0.0 {
        let half = (reach * (radius + closest)).sqrt() / speed;
        let scale = foot.abs() + half;
        for parameter in [foot - half, foot + half] {
            if let Some(parameter) = within(parameter, scale, domain) {
                let contact = Contact::Transversal;
                roots.push(Root { parameter, contact });
            }
        }
    }
    let deviation = move |from: f64, to: f64| {
        let (a, b) = (distance(from), distance(to));
        let nearest = if (from..=to).contains(&foot) {
            closest
        } else {
            a.min(b)
        };
        (a.max(b) - radius).max(radius - nearest)
    };
    Ok(Found {
        deviation: Box::new(deviation),
        roots,
    })
}
