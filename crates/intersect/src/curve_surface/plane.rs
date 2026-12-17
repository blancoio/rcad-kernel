//! A line with a plane. The height above the plane is linear along the
//! line, so its one root is found in closed form.

use super::{Found, Root, finite, within};
use crate::{Contact, IntersectError};
use geometry::{Curve, Line, Plane};

pub(super) fn line<'a>(line: &'a Line, plane: &'a Plane) -> Result<Found<'a>, IntersectError> {
    let (origin, normal) = (plane.frame().origin(), plane.frame().z_axis());
    let domain = line.domain();
    let height = move |t: f64| ((line.origin() + line.direction() * t) - origin).dot(normal);
    let start = finite(height(domain.start()))?;
    finite(height(domain.end()))?;
    let slope = line.direction().dot(normal);
    let mut roots = Vec::new();
    if slope != 0.0 {
        let step = start / slope;
        let scale = domain.start().abs() + step.abs();
        if let Some(parameter) = within(domain.start() - step, scale, domain) {
            let contact = Contact::Transversal;
            roots.push(Root { parameter, contact });
        }
    }
    let deviation = move |from: f64, to: f64| height(from).abs().max(height(to).abs());
    Ok(Found {
        deviation: Box::new(deviation),
        roots,
    })
}
