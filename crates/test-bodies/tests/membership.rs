//! Membership against points worked out by hand. The band is closed: a point
//! at exactly `band` from the boundary is in it, so each band edge is tested
//! with the band itself one ulp under, at and one ulp over the distance.

use geometry::{Frame, Point3, Vector3};
use numeric::Tolerance;
use test_bodies::membership::{Membership, Primitive};
use test_bodies::{BodyError, MAX_MM, world};

use Membership::{InBand, Inside, Outside};

fn point(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn frame(origin: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Frame {
    let vector = |[x, y, z]: [f64; 3]| Vector3::new(x, y, z);
    let [a, b, c] = origin;
    Frame::new(point(a, b, c), vector(z), vector(x), Tolerance::default()).unwrap()
}

fn block() -> Primitive {
    Primitive::block([4.0, 2.0, 1.0], &world(), Tolerance::default()).unwrap()
}

fn cylinder() -> Primitive {
    Primitive::cylinder(2.0, 4.0, &world(), Tolerance::default()).unwrap()
}

/// `p` is `distance` from the boundary on the side `beyond`: it is there with
/// the band one ulp under `distance`, and in the band at it and one ulp over.
fn band_edge(shape: &Primitive, p: Point3, distance: f64, beyond: Membership) {
    let found = [distance.next_down(), distance, distance.next_up()].map(|b| shape.classify(p, b));
    assert_eq!(found, [Some(beyond), Some(InBand), Some(InBand)], "{p:?}");
}

#[test]
fn the_block_centre_is_inside() {
    assert_eq!(block().classify(point(2.0, 1.0, 0.5), 0.25), Some(Inside));
}

#[test]
fn a_point_on_a_face_edge_or_corner_of_the_block_is_in_any_band() {
    let shape = block();
    for p in [
        point(0.0, 1.0, 0.5),
        point(4.0, 1.0, 0.5),
        point(2.0, 2.0, 0.5),
        point(2.0, 1.0, 0.0),
        point(4.0, 2.0, 0.5),
        point(4.0, 2.0, 1.0),
        point(0.0, 0.0, 0.0),
    ] {
        assert_eq!(shape.classify(p, 0.0), Some(InBand), "{p:?}");
        assert_eq!(shape.classify(p, 0.25), Some(InBand), "{p:?}");
    }
}

#[test]
fn the_band_inside_a_block_face_is_closed() {
    let p = point(0.25, 1.0, 0.5);
    band_edge(&block(), p, 0.25, Inside);
}

#[test]
fn the_band_outside_a_block_face_is_closed() {
    let p = point(4.25, 1.0, 0.5);
    band_edge(&block(), p, 0.25, Outside);
}

#[test]
fn the_nearest_face_inside_the_block_sets_the_distance() {
    // 0.5 from the faces at z = 0 and z = 1, further from the rest.
    let p = point(2.0, 1.0, 0.5);
    band_edge(&block(), p, 0.5, Inside);
}

#[test]
fn a_small_distance_from_a_face_of_a_large_block_is_not_rounded_away() {
    let shape = Primitive::block([1e6, 2.0, 1.0], &world(), Tolerance::default()).unwrap();
    band_edge(&shape, point(1e-9, 1.0, 0.5), 1e-9, Inside);
    band_edge(&shape, point(1e6 - 0.5, 1.0, 0.5), 0.5, Inside);
}

#[test]
fn outside_an_edge_the_distance_is_euclidean() {
    // 3/16 past x = 4 and 1/4 past y = 2: 5/16 from the edge, not 1/4.
    let p = point(4.1875, 2.25, 0.5);
    band_edge(&block(), p, 0.3125, Outside);
    assert_eq!(block().classify(p, 0.25), Some(Outside));
}

#[test]
fn outside_a_corner_the_distance_is_euclidean() {
    // 1/4, 1/2 and 1/2 past the corner at the origin: 3/4 from it.
    let p = point(-0.25, -0.5, -0.5);
    band_edge(&block(), p, 0.75, Outside);
}

#[test]
fn the_cylinder_axis_is_inside_up_to_the_caps() {
    let shape = cylinder();
    assert_eq!(shape.classify(point(0.0, 0.0, 2.0), 0.25), Some(Inside));
    band_edge(&shape, point(0.0, 0.0, 0.25), 0.25, Inside);
    band_edge(&shape, point(0.0, 0.0, 4.5), 0.5, Outside);
    assert_eq!(shape.classify(point(0.0, 0.0, 4.0), 0.0), Some(InBand));
}

#[test]
fn the_band_round_the_cylinder_side_is_closed() {
    let shape = cylinder();
    // On the side, then 1/4 out and 1/4 in.
    assert_eq!(shape.classify(point(0.0, 2.0, 2.0), 0.0), Some(InBand));
    assert_eq!(shape.classify(point(-2.0, 0.0, 2.0), 0.0), Some(InBand));
    band_edge(&shape, point(0.0, -2.25, 2.0), 0.25, Outside);
    band_edge(&shape, point(1.75, 0.0, 2.0), 0.25, Inside);
}

#[test]
fn outside_the_rim_the_distance_is_euclidean() {
    // 3/16 out from the side and 1/4 over the top: 5/16 from the rim.
    let p = point(2.1875, 0.0, 4.25);
    band_edge(&cylinder(), p, 0.3125, Outside);
    assert_eq!(cylinder().classify(point(2.0, 0.0, 4.0), 0.0), Some(InBand));
}

#[test]
fn a_placed_block_is_classified_in_its_own_axes() {
    // z along the model's x and x along the model's y: local (a, b, c) is at
    // (c, a, b) + origin.
    let frame = frame([10.0, 20.0, 30.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let shape = Primitive::block([4.0, 2.0, 1.0], &frame, Tolerance::default()).unwrap();
    assert_eq!(shape.classify(point(10.5, 22.0, 31.0), 0.25), Some(Inside));
    band_edge(&shape, point(10.25, 22.0, 31.0), 0.25, Inside);
    // Local (2, 1, 0.5) at the world frame would be outside here.
    assert_eq!(shape.classify(point(2.0, 1.0, 0.5), 0.25), Some(Outside));
}

#[test]
fn a_cylinder_along_x_is_classified_in_its_own_axes() {
    let frame = frame([5.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let shape = Primitive::cylinder(2.0, 4.0, &frame, Tolerance::default()).unwrap();
    assert_eq!(shape.classify(point(7.0, 0.0, 0.0), 0.25), Some(Inside));
    band_edge(&shape, point(9.5, 0.0, 0.0), 0.5, Outside);
    band_edge(&shape, point(7.0, 0.0, 2.25), 0.25, Outside);
}

#[test]
fn a_bad_point_or_band_has_no_answer() {
    let shape = block();
    assert_eq!(shape.classify(point(f64::NAN, 1.0, 0.5), 0.25), None);
    assert_eq!(shape.classify(point(f64::INFINITY, 1.0, 0.5), 0.25), None);
    assert_eq!(shape.classify(point(2.0, 1.0, 0.5), -0.0), Some(Inside));
    assert_eq!(shape.classify(point(2.0, 1.0, 0.5), -1e-300), None);
    assert_eq!(shape.classify(point(2.0, 1.0, 0.5), f64::NAN), None);
    assert_eq!(shape.classify(point(2.0, 1.0, 0.5), f64::INFINITY), None);
}

#[test]
fn a_finite_point_whose_squared_distance_overflows_is_outside() {
    assert_eq!(
        block().classify(point(1e300, 0.0, 0.0), 0.25),
        Some(Outside)
    );
    assert_eq!(
        block().classify(point(1e300, 1e300, 1e300), 0.25),
        Some(Outside)
    );
    assert_eq!(
        cylinder().classify(point(1e300, 1e300, 1e300), 0.25),
        Some(Outside)
    );
}

#[test]
fn sizes_and_placements_are_checked_as_the_builders_check_them() {
    let tolerance = Tolerance::default();
    let linear = tolerance.linear();
    assert!(Primitive::block([linear, 1.0, MAX_MM], &world(), tolerance).is_ok());
    assert!(matches!(
        Primitive::block([linear.next_down(), 1.0, 1.0], &world(), tolerance),
        Err(BodyError::Size { .. })
    ));
    assert!(matches!(
        Primitive::cylinder(1.0, MAX_MM.next_up(), &world(), tolerance),
        Err(BodyError::Size { .. })
    ));
    let at = |z: f64| frame([0.0, 0.0, z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    assert!(Primitive::cylinder(1.0, 1.0, &at(-MAX_MM), tolerance).is_ok());
    assert!(matches!(
        Primitive::cylinder(1.0, 1.0, &at(-MAX_MM.next_up()), tolerance),
        Err(BodyError::TooFar { .. })
    ));
}

#[test]
fn union_intersection_and_difference_take_the_band_when_unsure() {
    let all = [Inside, InBand, Outside];
    let expected_union = [
        [Inside, Inside, Inside],
        [Inside, InBand, InBand],
        [Inside, InBand, Outside],
    ];
    let expected_intersection = [
        [Inside, InBand, Outside],
        [InBand, InBand, Outside],
        [Outside, Outside, Outside],
    ];
    let expected_difference = [
        [Outside, InBand, Inside],
        [Outside, InBand, InBand],
        [Outside, Outside, Outside],
    ];
    for (i, a) in all.into_iter().enumerate() {
        for (j, b) in all.into_iter().enumerate() {
            assert_eq!(a.union(b), expected_union[i][j], "{a:?} ∪ {b:?}");
            assert_eq!(
                a.intersection(b),
                expected_intersection[i][j],
                "{a:?} ∩ {b:?}"
            );
            assert_eq!(a.difference(b), expected_difference[i][j], "{a:?} − {b:?}");
        }
    }
}

#[test]
fn a_block_less_a_cylinder_by_hand() {
    let tolerance = Tolerance::default();
    let a = Primitive::block([4.0, 4.0, 4.0], &world(), tolerance).unwrap();
    let frame = frame([2.0, 2.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    let b = Primitive::cylinder(1.0, 4.0, &frame, tolerance).unwrap();
    let both = |p: Point3| {
        let band = 0.125;
        Some(a.classify(p, band)?.difference(b.classify(p, band)?))
    };
    assert_eq!(both(point(2.0, 2.0, 2.0)), Some(Outside));
    assert_eq!(both(point(3.5, 3.5, 2.0)), Some(Inside));
    assert_eq!(both(point(3.0, 2.0, 2.0)), Some(InBand));
    assert_eq!(both(point(5.0, 2.0, 2.0)), Some(Outside));
}
