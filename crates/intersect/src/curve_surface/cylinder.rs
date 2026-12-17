//! A line, circle or ellipse with a cylinder. Seen along the axis a line is a
//! straight line at speed `s` past a circle: its distance from the axis is
//! `hypot(s (t - t0), m)`, with `m` its closest approach to the axis. A
//! circle or an ellipse is an ellipse, and the square of its distance is a
//! trigonometric polynomial of degree 2, with up to four stationary points
//! and four roots.

use super::{Conic, Found, Root, finite, shift_between, trig, within};
use crate::{Contact, IntersectError};
use geometry::{Curve, Cylinder, Line, Vector3};
use numeric::Tolerance;
use std::f64::consts::TAU;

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

/// A circle or an ellipse with a cylinder.
pub(super) fn conic<'a>(
    conic: &Conic<'a>,
    cylinder: &Cylinder,
    tolerance: Tolerance,
) -> Result<Found<'a>, IntersectError> {
    let (frame, radius) = (cylinder.frame(), cylinder.radius());
    let axis = frame.z_axis();
    let flat = |v: Vector3| axis.cross(v.cross(axis));
    let centre = flat(conic.frame.origin() - frame.origin());
    let x = flat(conic.frame.x_axis()) * conic.x_radius;
    let y = flat(conic.frame.y_axis()) * conic.y_radius;
    let distance = move |t: f64| (centre + x * t.cos() + y * t.sin()).length();
    // The square of the distance is `a + b cos t + c sin t + d cos 2t +
    // e sin 2t`.
    let (b, c) = (2.0 * centre.dot(x), 2.0 * centre.dot(y));
    let (d, e) = (0.5 * (x.dot(x) - y.dot(y)), x.dot(y));
    for coefficient in [b, c, d, e] {
        finite(coefficient)?;
    }
    let domain = conic.domain;
    let (start, end) = (domain.start(), domain.end());
    finite(distance(start))?;
    finite(distance(end))?;
    let stationary = trig::zeros(c, -b, 2.0 * e, -2.0 * d);
    let gap = move |t: f64| distance(t) - radius;
    // The stationary points of one turn from the start, in order. Between
    // two the distance is monotone, so each stretch has at most one root;
    // the last stretch runs on to the first point of the next turn.
    let mut cuts: Vec<f64> = stationary
        .iter()
        .map(|&s| start + (s - start).rem_euclid(TAU))
        .collect();
    cuts.sort_by(f64::total_cmp);
    let touching: Vec<bool> = cuts
        .iter()
        .map(|&cut| tolerance.is_zero(gap(cut)))
        .collect();
    let deviation = move |from: f64, to: f64| {
        let ends = gap(from).abs().max(gap(to).abs());
        stationary
            .iter()
            .filter_map(|&s| shift_between(s, from, to))
            .fold(ends, |most, t| most.max(gap(t).abs()))
    };
    let mut roots = Vec::new();
    let inside = |t: f64| within(t, t.abs() + TAU, domain);
    // Where `t`, or `t` less a turn, is in the domain, and the turn dropped.
    let placed = |t: f64| {
        [TAU, 0.0]
            .into_iter()
            .find_map(|turn| inside(t - turn).map(|parameter| (parameter, turn)))
    };
    for (&cut, _) in cuts.iter().zip(&touching).filter(|(_, touch)| **touch) {
        if let Some((parameter, _)) = placed(cut) {
            let contact = Contact::Tangent;
            roots.push(Root { parameter, contact });
        }
    }
    for (i, &from) in cuts.iter().enumerate() {
        let (j, to) = match cuts.get(i + 1) {
            Some(&next) => (i + 1, next),
            None => (0, cuts[0] + TAU),
        };
        let Some((parameter, turn)) = trig::bisect(&gap, from, to).and_then(placed) else {
            continue;
        };
        // A root beside a touch that is in the domain is part of the touch.
        let beside = |at: usize, cut: f64| touching[at] && inside(cut - turn).is_some();
        if !(beside(i, from) || beside(j, to)) {
            let contact = Contact::Transversal;
            roots.push(Root { parameter, contact });
        }
    }
    Ok(Found {
        deviation: Box::new(deviation),
        roots,
    })
}
