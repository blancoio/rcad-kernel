//! The oracle that measures a body by Green's theorem: volume, area and the
//! solid angle seen from a point.

use geometry::{Frame, Point3, Vector3};
use numeric::Tolerance;
use std::f64::consts::{PI, TAU};
use test_bodies::measure::{area, contains, face_integral, solid_angle, volume};
use test_bodies::{BlindHole, TestBody, block, block_with_blind_hole, cylinder, world};
use topology::MeasureOptions;

fn tolerance() -> Tolerance {
    Tolerance::default()
}

fn point(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn placed(origin: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Frame {
    let vector = |v: [f64; 3]| Vector3::new(v[0], v[1], v[2]);
    let [a, b, c] = origin;
    Frame::new(point(a, b, c), vector(z), vector(x), tolerance()).unwrap()
}

fn placements() -> [Frame; 3] {
    [
        world(),
        placed([1.0, 2.0, 3.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        placed([-4.0, 0.1, 7.0], [1.0, -2.0, 0.5], [0.3, 0.7, 2.0]),
    ]
}

fn near(what: &str, found: f64, wanted: f64, relative: f64) {
    let error = (found - wanted).abs();
    assert!(
        error <= relative * wanted.abs().max(1.0),
        "{what}: {found}, not {wanted}"
    );
}

fn hole() -> BlindHole {
    BlindHole {
        centre: [3.0, 2.5],
        radius: 1.0,
        depth: 2.0,
    }
}

fn solids(place: &Frame) -> [(&'static str, TestBody); 3] {
    [
        ("box", block([2.0, 3.0, 5.0], place, tolerance()).unwrap()),
        ("cylinder", cylinder(2.0, 3.0, place, tolerance()).unwrap()),
        (
            "holed box",
            block_with_blind_hole([6.0, 5.0, 4.0], hole(), place, tolerance()).unwrap(),
        ),
    ]
}

#[test]
fn an_integer_cornered_box_has_its_exact_volume_and_area() {
    let built = block([2.0, 3.0, 5.0], &world(), tolerance()).unwrap();
    assert_eq!(volume(&built.body).unwrap(), 30.0);
    assert_eq!(area(&built.body).unwrap(), 62.0);
}

#[test]
fn volume_and_area_equal_the_closed_forms() {
    for (i, place) in placements().iter().enumerate() {
        for (name, built) in solids(place) {
            let what = format!("{name} {i}");
            near(&what, volume(&built.body).unwrap(), built.facts.volume, 1e-11);
            near(&what, area(&built.body).unwrap(), built.facts.area, 1e-11);
        }
    }
}

#[test]
fn a_rigid_motion_does_not_change_the_measure() {
    let at_rest = solids(&world());
    for place in &placements()[1..] {
        for ((name, rest), (_, moved)) in at_rest.iter().zip(solids(place)) {
            near(
                name,
                volume(&moved.body).unwrap(),
                volume(&rest.body).unwrap(),
                1e-11,
            );
            near(
                name,
                area(&moved.body).unwrap(),
                area(&rest.body).unwrap(),
                1e-11,
            );
        }
    }
}

#[test]
fn the_oracle_agrees_with_the_areas_of_topology() {
    for (name, built) in solids(&world()) {
        let measured = built.body.area(&MeasureOptions::default()).unwrap();
        near(name, area(&built.body).unwrap(), measured.value(), 1e-9);
    }
}

#[test]
fn a_flipped_face_sense_changes_the_volume_of_a_box_by_twice_its_face() {
    // The face on the plane z = 0 of a 2 x 3 x 5 box: flux through it is
    // 1/3 of (0 - reference)·n times area, and it enters with the other sign.
    let mut built = block([2.0, 3.0, 5.0], &world(), tolerance()).unwrap();
    let before = volume(&built.body).unwrap();
    let faces: Vec<_> = built.body.faces().iter().map(|(h, _)| h).collect();
    for face in faces {
        let sense = built.body.faces().get(face).unwrap().same_sense();
        built.body.set_face_sense(face, !sense).unwrap();
    }
    assert_eq!(volume(&built.body).unwrap(), -before);
}

#[test]
fn a_function_integrates_over_a_face_with_a_hole() {
    let built = block_with_blind_hole([6.0, 5.0, 4.0], hole(), &world(), tolerance()).unwrap();
    let top = built
        .body
        .faces()
        .iter()
        .find(|(_, face)| face.inner_loops().len() == 1)
        .map(|(h, _)| h)
        .unwrap();
    let ones = face_integral(&built.body, top, &|_, _| 1.0).unwrap();
    near("top", ones, 30.0 - PI, 1e-12);
    // The integrand sees the point: x over the top face is 3 per mm² of the
    // block's top, less the hole, which is centred at x = 3.
    let moment = face_integral(&built.body, top, &|p, _| p.x).unwrap();
    near("moment", moment, 90.0 - 3.0 * PI, 1e-12);
}

#[test]
fn the_solid_angle_is_4_pi_inside_and_0_outside() {
    for (i, place) in placements().iter().enumerate() {
        let inside: [Point3; 3] = [
            point(1.0, 1.5, 2.5),
            point(0.5, 0.0, 1.0),
            point(1.0, 0.0, 1.5),
        ];
        let boxed = block([2.0, 3.0, 5.0], place, tolerance()).unwrap();
        let to_world = |p: Point3| {
            let m = place.origin()
                + place.x_axis() * p.x
                + place.y_axis() * p.y
                + place.z_axis() * p.z;
            m
        };
        let first = to_world(inside[0]);
        near("box", solid_angle(&boxed.body, &first).unwrap(), 4.0 * PI, 1e-9);
        assert!(contains(&boxed.body, &first).unwrap(), "box {i}");
        let out = to_world(point(1.0, 1.5, 6.0));
        near("box out", solid_angle(&boxed.body, &out).unwrap(), 0.0, 1e-9);
        assert!(!contains(&boxed.body, &out).unwrap(), "box {i}");
    }
}

#[test]
fn a_cylinder_and_a_box_with_a_hole_are_judged_by_the_angle() {
    let tube = cylinder(2.0, 3.0, &world(), tolerance()).unwrap();
    let on_axis = point(0.0, 0.0, 1.5);
    near("cylinder", solid_angle(&tube.body, &on_axis).unwrap(), 4.0 * PI, 1e-9);
    let near_wall = point(1.9, 0.0, 1.5);
    assert!(contains(&tube.body, &near_wall).unwrap());
    // Across the seam.
    assert!(contains(&tube.body, &point(1.9, 0.01, 1.5)).unwrap());
    assert!(!contains(&tube.body, &point(2.1, 0.0, 1.5)).unwrap());
    assert!(!contains(&tube.body, &point(0.0, 0.0, 3.5)).unwrap());

    let holed = block_with_blind_hole([6.0, 5.0, 4.0], hole(), &world(), tolerance()).unwrap();
    // In the hole is outside the solid; under its floor is inside.
    near("in the hole", solid_angle(&holed.body, &point(3.0, 2.5, 3.0)).unwrap(), 0.0, 1e-9);
    assert!(contains(&holed.body, &point(3.0, 2.5, 1.0)).unwrap());
    assert!(contains(&holed.body, &point(0.5, 0.5, 3.5)).unwrap());
}

/// What a point on the boundary of a body whose faces there are flat gets: the
/// part of the full sphere that the body covers about it. 2π on a face, π on an
/// edge of a box, π/2 at a corner. A point exactly on a face is not inside, nor
/// outside: `contains` is not asked about it.
#[test]
fn a_point_on_a_flat_boundary_gets_the_fraction_the_body_covers() {
    let boxed = block([2.0, 3.0, 5.0], &world(), tolerance()).unwrap();
    let cases = [
        ("face", point(1.0, 1.5, 0.0), TAU),
        ("far face", point(2.0, 1.0, 4.0), TAU),
        ("edge", point(1.0, 0.0, 0.0), PI),
        ("far edge", point(2.0, 3.0, 2.0), PI),
        ("corner", point(0.0, 0.0, 0.0), PI / 2.0),
        ("far corner", point(2.0, 3.0, 5.0), PI / 2.0),
    ];
    for (what, p, wanted) in cases {
        near(what, solid_angle(&boxed.body, &p).unwrap(), wanted, 1e-9);
    }
}

#[test]
fn just_inside_and_just_outside_a_face_edge_and_corner() {
    let boxed = block([2.0, 3.0, 5.0], &world(), tolerance()).unwrap();
    for d in [1e-3, 1e-6, 1e-9] {
        let inside = [
            point(1.0, 1.5, d),
            point(d, 1.5, 2.5),
            point(d, d, 2.5),
            point(d, d, d),
            point(2.0 - d, 3.0 - d, 5.0 - d),
        ];
        let outside = [
            point(1.0, 1.5, -d),
            point(-d, 1.5, 2.5),
            point(-d, -d, 2.5),
            point(-d, -d, -d),
            point(2.0 + d, 3.0 + d, 5.0 + d),
        ];
        for p in inside {
            assert!(contains(&boxed.body, &p).unwrap(), "{p:?} at {d}");
            near("inside", solid_angle(&boxed.body, &p).unwrap(), 4.0 * PI, 1e-2);
        }
        for p in outside {
            assert!(!contains(&boxed.body, &p).unwrap(), "{p:?} at {d}");
            near("outside", solid_angle(&boxed.body, &p).unwrap(), 0.0, 1e-2);
        }
    }
}

#[test]
fn just_inside_and_just_outside_a_curved_wall() {
    let tube = cylinder(2.0, 3.0, &world(), tolerance()).unwrap();
    for d in [1e-3, 1e-6] {
        assert!(contains(&tube.body, &point(2.0 - d, 0.0, 1.5)).unwrap());
        assert!(!contains(&tube.body, &point(2.0 + d, 0.0, 1.5)).unwrap());
        assert!(contains(&tube.body, &point(0.0, 2.0 - d, 1.5)).unwrap());
        assert!(!contains(&tube.body, &point(0.0, -2.0 - d, 1.5)).unwrap());
    }
}
