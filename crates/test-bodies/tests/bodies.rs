//! The bodies against counts and sizes worked out by hand, and against area and
//! volume measured from their own surfaces.

use crate::measure;

use geometry::{Frame, Point3, Vector3};
use measure::{area_and_volume, largest_gap};
use numeric::Tolerance;
use std::f64::consts::PI;
use test_bodies::{
    BlindHole, BodyError, MAX_MM, TestBody, block, block_with_blind_hole, cylinder, half_cylinder,
    world,
};

type Built = Result<TestBody, BodyError>;

fn tolerance() -> Tolerance {
    Tolerance::default()
}

fn frame(origin: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Frame {
    let [a, b, c] = origin;
    let vector = |v: [f64; 3]| Vector3::new(v[0], v[1], v[2]);
    Frame::new(Point3::new(a, b, c), vector(z), vector(x), tolerance()).unwrap()
}

/// At the origin, upside down, rotated about no axis in particular, and that
/// again at the far corner of where a placement can be.
fn placements() -> [Frame; 4] {
    let far = [MAX_MM, -MAX_MM, MAX_MM];
    let (z, x) = ([1.0, -2.0, 0.5], [0.3, 0.7, 2.0]);
    [
        world(),
        frame([1.0, 2.0, 3.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        frame([-4.0, 0.1, 7.0], z, x),
        frame(far, z, x),
    ]
}

/// The block and cylinder are the fixtures, byte for byte.
#[test]
fn the_block_and_cylinder_equal_the_fixtures() {
    let block = block([1.0; 3], &world(), tolerance()).unwrap();
    let cylinder = cylinder(1.0, 2.0, &world(), tolerance()).unwrap();
    for (name, built) in [("box", block), ("cylinder", cylinder)] {
        let path = format!(
            "{}/../topology/examples/data/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let fixture = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let record = built.body.record().unwrap();
        let json = serde_json::to_string_pretty(&record).unwrap() + "\n";
        assert_eq!(json, fixture, "{name}");
    }
}

/// What a body must be, by hand.
struct Expected {
    /// Vertices, edges, faces, loops and genus.
    counts: [usize; 5],
    area: f64,
    volume: f64,
}

fn check(what: &str, built: Built, expected: &Expected) {
    let TestBody { body, facts } = built.unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(body.validate(tolerance()), Ok(()), "{what}");
    assert_eq!(body.shells().len(), 1, "{what}");

    let [vertices, edges, faces, loops, genus] = expected.counts;
    let counted = [
        body.vertices().len(),
        body.edges().len(),
        body.faces().len(),
        body.loops().len(),
    ];
    assert_eq!(counted, [vertices, edges, faces, loops], "{what}");
    let stated = [
        facts.vertices,
        facts.edges,
        facts.faces,
        facts.loops,
        facts.genus,
    ];
    assert_eq!(stated, expected.counts, "{what}");
    // Euler-Poincaré for one shell: V - E + F - (L - F) = 2 - 2G.
    assert_eq!(vertices + 2 * faces + 2 * genus, edges + loops + 2);

    // A coordinate is rounded by about 1e-16 of itself.
    let reach = body
        .vertices()
        .iter()
        .flat_map(|(_, v)| [v.position().x, v.position().y, v.position().z])
        .fold(0.0, |most: f64, c| most.max(c.abs()));
    let rounding = 16.0 * f64::EPSILON * reach;
    let gap = largest_gap(&body);
    assert!(gap <= rounding, "{what}: {gap:e} apart");

    let near = |name: &str, found: f64, wanted: f64, relative: f64| {
        let error = (found / wanted - 1.0).abs();
        assert!(error <= relative, "{what}: {name} {found}, not {wanted}");
    };
    near("stated area", facts.area, expected.area, 1e-15);
    near("stated volume", facts.volume, expected.volume, 1e-15);
    let (area, volume) = area_and_volume(&body);
    // The sizes here are all over 1 mm, so this is relative to the smallest.
    near("area", area, expected.area, 1e-12 + rounding);
    near("volume", volume, expected.volume, 1e-12 + rounding);
}

#[test]
fn a_block_has_the_facts_worked_out_by_hand() {
    let expected = Expected {
        counts: [8, 12, 6, 6, 0],
        area: 62.0, // 2 (2*3 + 3*5 + 5*2)
        volume: 30.0,
    };
    for (i, place) in placements().iter().enumerate() {
        let built = block([2.0, 3.0, 5.0], place, tolerance());
        check(&format!("block {i}"), built, &expected);
    }
}

#[test]
fn a_cylinder_has_the_facts_worked_out_by_hand() {
    let expected = Expected {
        counts: [2, 3, 3, 3, 0],
        area: 20.0 * PI,   // 2π 2*3 round, and two caps of 4π
        volume: 12.0 * PI, // 4π * 3
    };
    for (i, place) in placements().iter().enumerate() {
        let built = cylinder(2.0, 3.0, place, tolerance());
        check(&format!("cylinder {i}"), built, &expected);
    }
}

#[test]
fn a_half_cylinder_has_the_facts_worked_out_by_hand() {
    let expected = Expected {
        counts: [4, 6, 4, 4, 0],
        area: 10.0 * PI + 12.0, // π 2*3 round, 4*3 flat, two ends of 2π
        volume: 6.0 * PI,
    };
    for (i, place) in placements().iter().enumerate() {
        let built = half_cylinder(2.0, 3.0, place, tolerance());
        check(&format!("half cylinder {i}"), built, &expected);
    }
}

/// Off centre, so that x and y can't be exchanged.
const HOLE: BlindHole = BlindHole {
    centre: [6.0, 3.0],
    radius: 2.0,
    depth: 3.0,
};

#[test]
fn a_block_with_a_blind_hole_has_the_facts_worked_out_by_hand() {
    let expected = Expected {
        // A block's 8, 12, 6 and 6. The hole adds two circles and a seam, with
        // a vertex at each end; a wall and a floor; and a loop on the top.
        counts: [10, 15, 8, 9, 0],
        area: 340.0 + 12.0 * PI, // 2 (10*8 + 8*5 + 5*10), and 2π 2*3 of wall
        volume: 400.0 - 12.0 * PI, // 4π * 3 less
    };
    for (i, place) in placements().iter().enumerate() {
        let built = block_with_blind_hole([10.0, 8.0, 5.0], HOLE, place, tolerance());
        check(&format!("block with a hole {i}"), built, &expected);
    }
}

// Sizes a million and more apart.
#[test]
fn thin_and_large_bodies_have_their_area_and_volume() {
    let thin = tolerance().linear();
    let built = [
        block([MAX_MM, MAX_MM, thin], &world(), tolerance()),
        block([thin, 1.0, MAX_MM], &world(), tolerance()),
        cylinder(MAX_MM, thin, &world(), tolerance()),
        cylinder(thin, MAX_MM, &world(), tolerance()),
        half_cylinder(MAX_MM, thin, &world(), tolerance()),
        half_cylinder(thin, MAX_MM, &world(), tolerance()),
    ];
    for (i, built) in built.into_iter().enumerate() {
        let TestBody { body, facts } = built.unwrap();
        assert_eq!(body.validate(tolerance()), Ok(()), "{i}");
        let (area, volume) = area_and_volume(&body);
        assert!((area / facts.area - 1.0).abs() < 1e-12, "{i}: {area}");
        assert!((volume / facts.volume - 1.0).abs() < 1e-12, "{i}: {volume}");
    }
}

/// Local x runs along model y, local y against model x, and local z along
/// model z, from (10, 20, 30).
fn turned() -> Frame {
    frame([10.0, 20.0, 30.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])
}

/// The vertices, sorted.
fn positions(built: Built) -> Vec<[f64; 3]> {
    let body = built.unwrap().body;
    let mut all: Vec<_> = body
        .vertices()
        .iter()
        .map(|(_, v)| [v.position().x, v.position().y, v.position().z])
        .collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    all
}

fn assert_positions(built: Built, expected: &[[f64; 3]]) {
    let found = positions(built);
    assert_eq!(found.len(), expected.len());
    for (a, b) in found.iter().flatten().zip(expected.iter().flatten()) {
        assert!((a - b).abs() < 1e-14, "{found:?}, not {expected:?}");
    }
}

#[test]
fn a_block_is_where_its_placement_puts_it() {
    let expected = [
        [7.0, 20.0, 30.0],
        [7.0, 20.0, 35.0],
        [7.0, 22.0, 30.0],
        [7.0, 22.0, 35.0],
        [10.0, 20.0, 30.0],
        [10.0, 20.0, 35.0],
        [10.0, 22.0, 30.0],
        [10.0, 22.0, 35.0],
    ];
    assert_positions(block([2.0, 3.0, 5.0], &turned(), tolerance()), &expected);
}

// The seam is on local +x.
#[test]
fn a_cylinder_is_where_its_placement_puts_it() {
    let expected = [[10.0, 22.0, 30.0], [10.0, 22.0, 33.0]];
    assert_positions(cylinder(2.0, 3.0, &turned(), tolerance()), &expected);
}

// The flat side is on local y = 0, and the curved one at local y > 0.
#[test]
fn a_half_cylinder_is_where_its_placement_puts_it() {
    let build = || half_cylinder(2.0, 3.0, &turned(), tolerance());
    let expected = [
        [10.0, 18.0, 30.0],
        [10.0, 18.0, 33.0],
        [10.0, 22.0, 30.0],
        [10.0, 22.0, 33.0],
    ];
    assert_positions(build(), &expected);

    let body = build().unwrap().body;
    let halfway: Vec<_> = body
        .edges()
        .iter()
        .map(|(_, e)| e.curve())
        .map(|c| c.evaluate(c.domain().start() + c.domain().length() / 2.0))
        .map(|p| p.unwrap().x)
        .collect();
    // The two arcs go 2 mm towards local +y, which is model -x.
    let arcs = halfway.iter().filter(|&&x| (x - 8.0).abs() < 1e-14).count();
    let straight = halfway.iter().filter(|&&x| (x - 10.0).abs() < 1e-14);
    assert_eq!((arcs, straight.count()), (2, 4), "{halfway:?}");
}

// The hole is drilled down from the top, with its seam on its local +x side.
#[test]
fn a_blind_hole_is_where_it_is_asked_for() {
    let built = block_with_blind_hole([10.0, 8.0, 5.0], HOLE, &turned(), tolerance());
    let expected = [
        [2.0, 20.0, 30.0],
        [2.0, 20.0, 35.0],
        [2.0, 30.0, 30.0],
        [2.0, 30.0, 35.0],
        // Local (6 + 2, 3), from the floor at 5 - 3 to the top.
        [7.0, 28.0, 32.0],
        [7.0, 28.0, 35.0],
        [10.0, 20.0, 30.0],
        [10.0, 20.0, 35.0],
        [10.0, 30.0, 30.0],
        [10.0, 30.0, 35.0],
    ];
    assert_positions(built, &expected);
}

/// Whether the builder refused a size, rather than anything else.
fn refused(built: Built) -> bool {
    match built {
        Ok(TestBody { body, .. }) => {
            assert_eq!(body.validate(tolerance()), Ok(()));
            false
        }
        Err(BodyError::Size { .. }) => true,
        Err(other) => panic!("{other}"),
    }
}

/// The size that a builder refused, and its value.
fn refused_size(built: Built) -> (&'static str, f64) {
    match built {
        Err(BodyError::Size { what, value }) => (what, value),
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("built"),
    }
}

#[test]
fn a_refused_size_is_named_with_its_value() {
    for (bad, name) in [
        ([-2.0, 1.0, 1.0], "size in x"),
        ([1.0, -2.0, 1.0], "size in y"),
        ([1.0, 1.0, -2.0], "size in z"),
    ] {
        let found = refused_size(block(bad, &world(), tolerance()));
        assert_eq!(found, (name, -2.0));
    }
    let found = refused_size(cylinder(-2.0, 1.0, &world(), tolerance()));
    assert_eq!(found, ("radius", -2.0));
    let found = refused_size(cylinder(1.0, -2.0, &world(), tolerance()));
    assert_eq!(found, ("height", -2.0));
    let found = refused_size(half_cylinder(-2.0, 1.0, &world(), tolerance()));
    assert_eq!(found, ("radius", -2.0));
    let found = refused_size(half_cylinder(1.0, -2.0, &world(), tolerance()));
    assert_eq!(found, ("height", -2.0));

    // In a 10 x 8 x 5 block, each hole is wrong in one way.
    for (centre, radius, depth, expected) in [
        ([5.0, 4.0], -2.0, 3.0, ("radius of the hole", -2.0)),
        ([5.0, 4.0], 2.0, -3.0, ("depth of the hole", -3.0)),
        ([1.0, 4.0], 2.0, 3.0, ("wall at x = 0", -1.0)),
        ([9.0, 4.0], 2.0, 3.0, ("wall at the far x", -1.0)),
        ([5.0, 1.0], 2.0, 3.0, ("wall at y = 0", -1.0)),
        ([5.0, 7.0], 2.0, 3.0, ("wall at the far y", -1.0)),
        ([5.0, 4.0], 2.0, 6.0, ("floor under the hole", -1.0)),
    ] {
        let hole = BlindHole {
            centre,
            radius,
            depth,
        };
        let built = block_with_blind_hole([10.0, 8.0, 5.0], hole, &world(), tolerance());
        assert_eq!(refused_size(built), expected);
    }

    let text = BodyError::Size {
        what: "radius",
        value: -2.0,
    }
    .to_string();
    assert!(text.starts_with("radius is -2 mm"), "{text}");
}

/// `build` refuses sizes by the tolerance it is given, on both sides of the
/// default one.
fn check_tolerance(what: &str, build: impl Fn(f64, Tolerance) -> Built) {
    for linear in [1e-7, 1e-2] {
        let t = Tolerance::new(linear, tolerance().angular()).unwrap();
        let built = build(linear, t).unwrap_or_else(|e| panic!("{what} {linear}: {e}"));
        assert_eq!(built.body.validate(t), Ok(()), "{what} {linear}");
        assert!(refused(build(linear.next_down(), t)), "{what} {linear}");
    }
}

#[test]
fn a_builder_uses_the_tolerance_it_is_given() {
    check_tolerance("block", |s, t| block([1.0, s, 1.0], &world(), t));
    check_tolerance("radius", |s, t| cylinder(s, 1.0, &world(), t));
    check_tolerance("height", |s, t| cylinder(1.0, s, &world(), t));
    check_tolerance("half radius", |s, t| half_cylinder(s, 1.0, &world(), t));
    check_tolerance("half height", |s, t| half_cylinder(1.0, s, &world(), t));
}

// Every other test of the limit is written in terms of the constant.
#[test]
fn the_largest_model_is_a_kilometre() {
    let largest = block([1e6; 3], &world(), tolerance());
    assert!(!refused(largest));
    assert!(refused(block(
        [1e6_f64.next_up(); 3],
        &world(),
        tolerance()
    )));
}

/// `build` takes every size from the tolerance to `MAX_MM`, both included, and
/// nothing else.
fn check_size_limits(what: &str, build: impl Fn(f64) -> Built) {
    let least = tolerance().linear();
    for good in [least, least.next_up(), MAX_MM.next_down(), MAX_MM] {
        assert!(!refused(build(good)), "{what}: {good:e}");
    }
    let bad = [
        least.next_down(),
        MAX_MM.next_up(),
        0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for bad in bad {
        assert!(refused(build(bad)), "{what}: {bad:e}");
    }
}

#[test]
fn a_block_takes_sizes_from_the_tolerance_to_the_largest_model() {
    for axis in 0..3 {
        check_size_limits(&format!("axis {axis}"), |s| {
            let mut size = [1.0; 3];
            size[axis] = s;
            block(size, &world(), tolerance())
        });
    }
}

#[test]
fn a_cylinder_takes_sizes_from_the_tolerance_to_the_largest_model() {
    check_size_limits("radius", |r| cylinder(r, 1.0, &world(), tolerance()));
    check_size_limits("height", |h| cylinder(1.0, h, &world(), tolerance()));
}

#[test]
fn a_half_cylinder_takes_sizes_from_the_tolerance_to_the_largest_model() {
    check_size_limits("radius", |r| half_cylinder(r, 1.0, &world(), tolerance()));
    check_size_limits("height", |h| half_cylinder(1.0, h, &world(), tolerance()));
}

// With a tolerance that is a power of two, every size below is exact, and so
// is what the hole leaves of the block.
#[test]
fn a_blind_hole_leaves_at_least_the_tolerance_all_round() {
    let step = 2.0_f64.powi(-16);
    let finer = step / 1024.0;
    let t = Tolerance::new(step, tolerance().angular()).unwrap();
    // From the hole's axis to each side of the block, and from its floor down.
    let build = |west: f64, east: f64, south: f64, north: f64, floor: f64| {
        let size = [west + east, south + north, 2.0 + floor];
        let hole = BlindHole {
            centre: [west, south],
            radius: 1.0,
            depth: 2.0,
        };
        block_with_blind_hole(size, hole, &world(), t)
    };
    for which in 0..5 {
        let with = |thickness: f64| {
            let mut left = [1.0; 5];
            left[which] = thickness;
            let [w, e, s, n, floor] = left;
            build(1.0 + w, 1.0 + e, 1.0 + s, 1.0 + n, floor)
        };
        for good in [step, step + finer] {
            let built = with(good).unwrap_or_else(|e| panic!("{which}: {e}"));
            assert_eq!(built.body.validate(t), Ok(()), "{which}");
            let (area, volume) = area_and_volume(&built.body);
            assert!((area / built.facts.area - 1.0).abs() < 1e-12);
            assert!((volume / built.facts.volume - 1.0).abs() < 1e-12);
        }
        for bad in [step - finer, 0.0, -0.5] {
            assert!(refused(with(bad)), "{which}: {bad:e}");
        }
    }
}

#[test]
fn a_blind_hole_has_the_size_limits_of_a_cylinder() {
    let least = tolerance().linear();
    let build = |radius: f64, depth: f64, x: f64| {
        let hole = BlindHole {
            centre: [x, 4.0],
            radius,
            depth,
        };
        block_with_blind_hole([10.0, 8.0, 5.0], hole, &world(), tolerance())
    };
    for good in [least, least.next_up()] {
        assert!(!refused(build(good, 1.0, 5.0)), "radius {good:e}");
    }
    // At a coordinate of 5 a depth is rounded, so this is not `least` itself.
    assert!(!refused(build(1.0, least * 1.001, 5.0)));
    for bad in [least.next_down(), 0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(refused(build(bad, 1.0, 5.0)), "radius {bad:e}");
        assert!(refused(build(1.0, bad, 5.0)), "depth {bad:e}");
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(refused(build(1.0, 1.0, bad)), "centre {bad:e}");
    }
}

#[test]
fn a_placement_can_be_as_far_as_the_largest_model_and_no_further() {
    for axis in 0..3 {
        for sign in [1.0, -1.0] {
            let build = |c: f64| {
                let mut origin = [0.0; 3];
                origin[axis] = sign * c;
                let place = frame(origin, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
                [
                    block([1.0; 3], &place, tolerance()),
                    cylinder(1.0, 1.0, &place, tolerance()),
                    half_cylinder(1.0, 1.0, &place, tolerance()),
                    block_with_blind_hole([10.0, 8.0, 5.0], HOLE, &place, tolerance()),
                ]
            };
            for good in [MAX_MM.next_down(), MAX_MM] {
                assert!(build(good).iter().all(Result::is_ok), "{good}");
            }
            for built in build(MAX_MM.next_up()) {
                assert!(matches!(built, Err(BodyError::TooFar { .. })));
            }
        }
    }
}

// Rounding can put the ends of an edge that is exactly the tolerance long a
// little closer than it. That is refused: a body that is returned is valid.
#[test]
fn a_rotated_body_at_the_tolerance_is_valid_or_refused() {
    let least = tolerance().linear();
    let (mut valid, mut short) = (0, 0);
    for i in 0..50 {
        let a = f64::from(i);
        let place = frame(
            [a, -3.0 * a, 0.5],
            [a.sin(), a.cos(), 0.3],
            [0.2, 0.1, (2.0 * a).cos() + 2.0],
        );
        for built in [
            block([1.0, least, 2.0], &place, tolerance()),
            cylinder(1.0, least, &place, tolerance()),
            half_cylinder(1.0, least, &place, tolerance()),
        ] {
            match built {
                Ok(built) => {
                    valid += 1;
                    assert_eq!(built.body.validate(tolerance()), Ok(()));
                }
                Err(BodyError::Geometry(_)) => short += 1,
                Err(other) => panic!("{other}"),
            }
        }
    }
    // Both happen, so both are tested.
    assert!(valid > 0 && short > 0, "{valid} and {short}");
}
