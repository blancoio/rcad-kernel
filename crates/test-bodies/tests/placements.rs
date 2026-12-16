//! The seeded generator against known answers, quarter turns worked out by
//! hand, and the limits every generated placement must keep.

use geometry::{Frame, Point3, RigidTransform, Vector3};
use numeric::Tolerance;
use std::collections::BTreeSet;
use test_bodies::placements::{Placements, Rng, quarter_turn};
use test_bodies::{MAX_MM, block, world};

fn bits(frame: &Frame) -> [u64; 12] {
    let o = frame.origin();
    let [x, y, z] = [frame.x_axis(), frame.y_axis(), frame.z_axis()];
    [o.x, o.y, o.z, x.x, x.y, x.z, y.x, y.y, y.z, z.x, z.y, z.z].map(f64::to_bits)
}

fn axes(frame: &Frame) -> [Vector3; 3] {
    [frame.x_axis(), frame.y_axis(), frame.z_axis()]
}

fn is_signed_unit_axis(v: Vector3) -> bool {
    let c = [v.x, v.y, v.z];
    c.iter().filter(|c| c.abs() == 1.0).count() == 1 && c.iter().filter(|c| **c == 0.0).count() == 2
}

#[test]
fn the_generator_gives_splitmix64s_known_answers() {
    let mut rng = Rng::new(0);
    let found = [rng.next_u64(), rng.next_u64(), rng.next_u64()];
    assert_eq!(
        found,
        [
            0xe220_a839_7b1d_cdaf,
            0x6e78_9e6a_a1b9_65f4,
            0x06c4_5d18_8009_454f
        ]
    );
    let mut rng = Rng::new(1);
    let found = [rng.next_u64(), rng.next_u64(), rng.next_u64()];
    assert_eq!(
        found,
        [
            0x910a_2dec_8902_5cc1,
            0xbeeb_8da1_658e_ec67,
            0xf893_a2ee_fb32_555e
        ]
    );
}

#[test]
fn unit_values_are_in_zero_to_one_and_below_is_below() {
    let mut rng = Rng::new(7);
    for _ in 0..10_000 {
        let u = rng.unit();
        assert!((0.0..1.0).contains(&u), "{u}");
        assert!(rng.below(24) < 24);
        assert_eq!(rng.below(1), 0);
        assert_eq!(rng.below(0), 0);
    }
}

#[test]
fn unit_takes_the_top_53_bits() {
    let mut a = Rng::new(0);
    let mut b = Rng::new(0);
    assert_eq!(a.unit(), (b.next_u64() >> 11) as f64 / (1u64 << 53) as f64);
}

#[test]
fn the_same_seed_gives_the_same_placements_bit_for_bit() {
    let tolerance = Tolerance::default();
    let mut a = Placements::new(42, 10.0, tolerance).unwrap();
    let mut b = Placements::new(42, 10.0, tolerance).unwrap();
    let mut c = Placements::new(43, 10.0, tolerance).unwrap();
    let mut differ = false;
    for _ in 0..200 {
        let (ga, gb, gc) = (a.grid(), b.grid(), c.grid());
        assert_eq!(bits(&ga), bits(&gb));
        let (na, nb, nc) = (a.general(), b.general(), c.general());
        assert_eq!(bits(&na), bits(&nb));
        differ |= bits(&ga) != bits(&gc) || bits(&na) != bits(&nc);
    }
    assert!(differ, "another seed gives another sequence");
}

#[test]
fn turn_16_unshifted_is_the_world() {
    assert_eq!(bits(&quarter_turn(16, [0, 0, 0]).unwrap()), bits(&world()));
}

#[test]
fn turn_0_takes_local_z_to_the_models_x() {
    // z along +x, x along +y, so y along +z: local (1, 2, 3) is at
    // 1 (0, 1, 0) + 2 (0, 0, 1) + 3 (1, 0, 0) = (3, 1, 2), then shifted.
    let frame = quarter_turn(0, [10, -20, 30]).unwrap();
    let p = RigidTransform::new(frame)
        .apply_point(Point3::new(1.0, 2.0, 3.0))
        .unwrap();
    assert_eq!((p.x, p.y, p.z), (13.0, -19.0, 32.0));
}

#[test]
fn turn_5_points_local_z_backwards_along_x() {
    // z along -x; the axes square to -x are +y, -y, +z, -z, and spin 1 takes
    // the second, so x is along -y and y = z × x along +z.
    let frame = quarter_turn(5, [0, 0, 0]).unwrap();
    let [x, y, z] = axes(&frame);
    assert_eq!([x.x, x.y, x.z], [0.0, -1.0, 0.0]);
    assert_eq!([y.x, y.y, y.z], [0.0, 0.0, 1.0]);
    assert_eq!([z.x, z.y, z.z], [-1.0, 0.0, 0.0]);
}

#[test]
fn there_are_24_quarter_turns_all_exact_and_right_handed() {
    let mut seen = BTreeSet::new();
    for turn in 0..24 {
        let frame = quarter_turn(turn, [0, 0, 0]).unwrap();
        let [x, y, z] = axes(&frame);
        assert!([x, y, z].into_iter().all(is_signed_unit_axis), "{turn}");
        let c = x.cross(y);
        assert_eq!([c.x, c.y, c.z], [z.x, z.y, z.z], "{turn}");
        seen.insert(bits(&frame));
    }
    assert_eq!(seen.len(), 24);
    assert!(quarter_turn(24, [0, 0, 0]).is_none());
}

#[test]
fn grid_placements_are_exact_and_reach_every_turn() {
    // A linear tolerance of 1e-10 puts Body::transform's limit at 10 mm, so the
    // shifts run from -7 to 7.
    let tolerance = Tolerance::new(1e-10, Tolerance::default().angular()).unwrap();
    let mut placements = Placements::new(3, 2.5, tolerance).unwrap();
    let mut turns = BTreeSet::new();
    let largest = placements.bound().floor();
    assert_eq!(largest, 7.0);
    let mut shifts = BTreeSet::new();
    for _ in 0..2_000 {
        let frame = placements.grid();
        assert!(axes(&frame).into_iter().all(is_signed_unit_axis));
        let o = frame.origin();
        for c in [o.x, o.y, o.z] {
            assert_eq!(c.fract(), 0.0);
            assert!(c.abs() <= largest);
            shifts.insert(c.to_bits());
        }
        turns.insert(bits(&frame)[3..].to_vec());
    }
    assert_eq!(turns.len(), 24);
    assert!(shifts.contains(&largest.to_bits()) && shifts.contains(&(-largest).to_bits()));
}

#[test]
fn general_placements_stay_inside_the_bound() {
    let mut placements = Placements::new(5, 100.0, Tolerance::default()).unwrap();
    let bound = placements.bound();
    for _ in 0..10_000 {
        let frame = placements.general();
        let o = frame.origin();
        assert!([o.x, o.y, o.z].iter().all(|c| c.abs() <= bound));
        for v in axes(&frame) {
            assert!((v.length() - 1.0).abs() < 1e-15);
        }
    }
}

#[test]
fn the_bound_leaves_room_for_the_reach() {
    let tolerance = Tolerance::default();
    let bound = |reach: f64| Placements::new(0, reach, tolerance).map(|p| p.bound());
    let zero = bound(0.0).unwrap();
    assert!(zero < MAX_MM && zero > MAX_MM - 0.01);
    assert!(bound(1000.0).unwrap() <= MAX_MM - 1000.0);
    assert!(bound(MAX_MM).is_none());
    assert!(bound(-1.0).is_none());
    assert!(bound(f64::NAN).is_none());
    assert!(bound(f64::INFINITY).is_none());
}

#[test]
fn a_fine_tolerance_brings_the_bound_in() {
    // Body::transform refuses a vertex at 1e11 times the linear tolerance:
    // 1000 mm here, well inside MAX_MM.
    let tolerance = Tolerance::new(1e-8, Tolerance::default().angular()).unwrap();
    let bound = Placements::new(0, 10.0, tolerance).unwrap().bound();
    assert!(bound < 990.0 && bound > 989.99);
}

/// Points at `reach` from a body's origin, along its axes and towards its
/// corners, moved by `frame`.
fn far_points(frame: &Frame, reach: f64) -> Vec<Point3> {
    let move_ = RigidTransform::new(*frame);
    let diagonal = reach / 3f64.sqrt() * (1.0 - 1e-15);
    let mut local = Vec::new();
    for s in [-1.0, 1.0] {
        local.extend([
            [s * reach, 0.0, 0.0],
            [0.0, s * reach, 0.0],
            [0.0, 0.0, s * reach],
        ]);
        for t in [-1.0, 1.0] {
            for u in [-1.0, 1.0] {
                local.push([s * diagonal, t * diagonal, u * diagonal]);
            }
        }
    }
    local
        .into_iter()
        .map(|[x, y, z]| move_.apply_point(Point3::new(x, y, z)).unwrap())
        .collect()
}

#[test]
fn points_within_the_reach_land_inside_the_limit() {
    for tolerance in [Tolerance::default(), Tolerance::new(1e-8, 1e-10).unwrap()] {
        let limit = 1e11 * tolerance.linear();
        for reach in [0.0, 1.0, 0.25 * limit, 0.999 * limit] {
            let mut placements = Placements::new(11, reach, tolerance).unwrap();
            for _ in 0..500 {
                for frame in [placements.grid(), placements.general()] {
                    for p in far_points(&frame, reach) {
                        assert!([p.x, p.y, p.z].iter().all(|c| c.abs() < limit), "{p:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_block_of_full_reach_can_be_built_and_moved_by_every_placement() {
    let tolerance = Tolerance::default();
    let size = [4e5, 3e5, 5e5];
    // The far corner is 5e5 √2 from the origin.
    let reach = 707_107.0;
    let mut placements = Placements::new(17, reach, tolerance).unwrap();
    for _ in 0..20 {
        for frame in [placements.grid(), placements.general()] {
            assert!(block(size, &frame, tolerance).is_ok());
            let mut body = block(size, &world(), tolerance).unwrap().body;
            body.transform(&RigidTransform::new(frame), tolerance)
                .unwrap();
        }
    }
}

fn fine() -> Tolerance {
    Tolerance::new(1e-8, Tolerance::default().angular()).unwrap()
}

/// A unit block at the model's origin, moved so that its corner at its own
/// origin lands at `(-x, 0, 0)`, with no rounding.
fn moved_to(x: f64, tolerance: Tolerance) -> Result<(), topology::TopologyError> {
    let mut body = block([1.0; 3], &world(), tolerance).unwrap().body;
    let frame = Frame::new(
        Point3::new(-x, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 1.0),
        Vector3::new(1.0, 0.0, 0.0),
        tolerance,
    )
    .unwrap();
    body.transform(&RigidTransform::new(frame), tolerance)
}

#[test]
fn at_a_fine_tolerance_transform_refuses_a_vertex_at_1e11_tolerances() {
    // The limit placements restate is strict: a coordinate under it moves, one
    // at it or over it is refused.
    let tolerance = fine();
    let limit = 1e11 * tolerance.linear();
    assert!(limit < MAX_MM);
    assert_eq!(
        moved_to(limit, tolerance),
        Err(topology::TopologyError::TooFarFromOrigin)
    );
    assert!(moved_to(limit.next_down(), tolerance).is_ok());
    assert_eq!(
        moved_to(limit.next_up(), tolerance),
        Err(topology::TopologyError::TooFarFromOrigin)
    );
}

#[test]
fn the_placements_bound_at_reach_0_moves_at_a_fine_tolerance() {
    let tolerance = fine();
    let bound = Placements::new(0, 0.0, tolerance).unwrap().bound();
    assert!(moved_to(bound, tolerance).is_ok());
    assert!(bound < 1e11 * tolerance.linear());
}

#[test]
fn a_block_of_full_reach_is_moved_by_every_placement_at_a_fine_tolerance() {
    // Here Body::transform's limit, 1000 mm, binds and not MAX_MM, so a wrong
    // restatement of it in placements fails here.
    let tolerance = fine();
    let size = [400.0, 300.0, 500.0];
    let reach = 707.107;
    let mut placements = Placements::new(19, reach, tolerance).unwrap();
    for _ in 0..200 {
        for frame in [placements.grid(), placements.general()] {
            assert!(block(size, &frame, tolerance).is_ok());
            let mut body = block(size, &world(), tolerance).unwrap().body;
            body.transform(&RigidTransform::new(frame), tolerance)
                .unwrap();
        }
    }
}

#[test]
fn the_last_reach_with_room_has_a_bound_of_about_0() {
    // A bound of 0 or more is room (`>=`); f64 subtraction does not land on 0
    // exactly here, so the case pinned is the last reach with room and the
    // first without, a few ulps around the limit less the margin.
    let tolerance = fine();
    let limit = 1e11 * tolerance.linear();
    let mut reach = (limit - limit * 1e-9).next_down().next_down().next_down();
    let mut last = None;
    for _ in 0..7 {
        match Placements::new(0, reach, tolerance) {
            Some(p) => {
                assert!(last.is_none() || last == Some(reach.next_down()));
                assert!(p.bound() >= 0.0 && p.bound() < 1e-12, "{}", p.bound());
                last = Some(reach);
            }
            None => assert!(last.is_some()),
        }
        reach = reach.next_up();
    }
    let last = last.unwrap();
    assert!(Placements::new(0, last.next_up(), tolerance).is_none());
}

#[test]
fn a_bound_of_exactly_0_is_room() {
    // With a limit this small every sum is subnormal, so f64 subtraction is
    // exact and the bound lands on 0: `>=`, not `>`.
    let tolerance = Tolerance::new(1e-321, 1e-11).unwrap();
    let limit = 1e11 * tolerance.linear();
    let margin = limit * 1e-9;
    assert!(margin > 0.0 && limit < f64::MIN_POSITIVE);
    let reach = limit - margin;
    let placements = Placements::new(0, reach, tolerance).unwrap();
    assert_eq!(placements.bound(), 0.0);
    assert!(Placements::new(0, reach.next_up(), tolerance).is_none());
}
