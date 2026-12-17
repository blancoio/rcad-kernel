//! The p-curves that `closed_form_pcurve` gives on a cylinder and a cone are
//! lines, which is what `place_loops` moves, and a closed circle's goes
//! through `place_loops` to exactly one turn.

use super::fixtures::*;
use geometry::{
    Circle, Cone, Curve, Cylinder, Frame, Line, Line2, LoopPcurve, ParameterRange, Point3, Surface,
    Vector3, closed_form_pcurve, place_loops,
};
use numeric::Tolerance;
use std::f64::consts::TAU;

fn t() -> Tolerance {
    Tolerance::default()
}

fn at(origin: [f64; 3]) -> Frame {
    Frame::new(
        Point3::new(origin[0], origin[1], origin[2]),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        t(),
    )
    .unwrap()
}

/// The p-curve of `curve` on `surface`, which must be a line.
fn line_of(what: &str, curve: &dyn Curve, surface: &dyn Surface) -> Line2 {
    let pcurve =
        closed_form_pcurve(curve, surface, t()).unwrap_or_else(|| panic!("{what}: no closed form"));
    *pcurve
        .as_any()
        .downcast_ref::<Line2>()
        .unwrap_or_else(|| panic!("{what}: a closed form on a periodic surface is a Line2"))
}

fn shapes() -> (Cylinder, Cone) {
    let full = ParameterRange::FULL_TURN;
    (
        Cylinder::new(world(), 2.0, full, range(-1.0, 1.0), t()).unwrap(),
        Cone::new(world(), 2.0, 0.5, full, range(-1.0, 3.0), t()).unwrap(),
    )
}

#[test]
fn each_closed_circle_on_a_cylinder_or_cone_is_a_line_and_is_placed_in_exactly_a_turn() {
    let (cylinder, cone) = shapes();
    let full = ParameterRange::FULL_TURN;
    let cone_rim = 2.0 + 0.5f64.tan();
    let rows: [(&str, &dyn Surface, Circle); 2] = [
        (
            "a circle on a cylinder",
            &cylinder,
            Circle::new(at([0.0, 0.0, 0.5]), 2.0, full, t()).unwrap(),
        ),
        (
            "a circle on a cone",
            &cone,
            Circle::new(at([0.0, 0.0, 1.0]), cone_rim, full, t()).unwrap(),
        ),
    ];
    for (what, surface, circle) in rows {
        let line = line_of(what, &circle, surface);
        let mut loops = vec![vec![LoopPcurve::new(line, true)]];
        let extent = place_loops(surface, &mut loops, &mut [], t()).unwrap();
        assert_eq!(extent.u.1, extent.u.0 + TAU, "{what}");
        assert_eq!((extent.u.0 / GRID).fract(), 0.0, "{what}: on the grid");
    }
}

#[test]
fn a_ruling_of_each_is_a_line_too() {
    let (cylinder, cone) = shapes();
    let ruling = Line::new(
        Point3::new(0.0, 2.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        range(-1.0, 1.0),
        t(),
    )
    .unwrap();
    line_of("ruling on a cylinder", &ruling, &cylinder);
    let slanted = Line::new(
        Point3::new(2.0, 0.0, 0.0),
        Vector3::new(0.5f64.sin(), 0.0, 0.5f64.cos()),
        range(-0.5, 1.0),
        t(),
    )
    .unwrap();
    line_of("ruling on a cone", &slanted, &cone);
}
