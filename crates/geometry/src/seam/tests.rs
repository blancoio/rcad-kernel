//! Inline tests of the private core `place`, which takes the slack of each
//! direction as given. The surfaces' own rows, through `place_loops`, are in
//! `tests/seams/`.
//!
//! The tests state the symmetry of the two directions: the rules for `u` and
//! for `v` are the same rules, each on its own coordinate, so swapping the two
//! in every input swaps them in the result, bit for bit.

use super::{FaceExtent, LoopPcurve, SeamError, place};
use crate::{Curve2, Line2, ParameterRange, Point2, Vector2};
use std::f64::consts::TAU;

type Placed = Result<FaceExtent, SeamError>;

fn line(o: (f64, f64), w: (f64, f64), len: f64, forwards: bool) -> LoopPcurve {
    LoopPcurve {
        pcurve: Line2::new(
            Point2::new(o.0, o.1),
            Vector2::new(w.0, w.1),
            ParameterRange::new(0.0, len).unwrap(),
        )
        .unwrap(),
        forwards,
    }
}

/// `l` with `u` and `v` swapped in its origin and velocity.
fn transposed(l: &LoopPcurve) -> LoopPcurve {
    let (o, w) = (l.pcurve.origin(), l.pcurve.velocity());
    LoopPcurve {
        pcurve: Line2::new(
            Point2::new(o.v, o.u),
            Vector2::new(w.v, w.u),
            l.pcurve.domain(),
        )
        .unwrap(),
        forwards: l.forwards,
    }
}

fn transpose_all(loops: &[Vec<LoopPcurve>]) -> Vec<Vec<LoopPcurve>> {
    loops
        .iter()
        .map(|l| l.iter().map(transposed).collect())
        .collect()
}

fn bits(l: &LoopPcurve) -> [u64; 4] {
    let (o, w) = (l.pcurve.origin(), l.pcurve.velocity());
    [o.u.to_bits(), o.v.to_bits(), w.u.to_bits(), w.v.to_bits()]
}

fn assert_same(a: &[Vec<LoopPcurve>], b: &[Vec<LoopPcurve>], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: loops");
    for (la, lb) in a.iter().zip(b) {
        assert_eq!(la.len(), lb.len(), "{what}: halfedges");
        for (i, (x, y)) in la.iter().zip(lb).enumerate() {
            assert_eq!(bits(x), bits(y), "{what}: halfedge {i}");
            assert_eq!(x.forwards, y.forwards, "{what}: sense {i}");
            assert_eq!(x.pcurve.domain(), y.pcurve.domain(), "{what}: domain {i}");
        }
    }
}

fn swapped(r: &Placed) -> Placed {
    match r {
        Ok(e) => Ok(FaceExtent::new(e.v, e.u)),
        Err(e) => Err(e.clone()),
    }
}

/// A deterministic number in `0..n`.
fn pick(seed: &mut u64, n: u64) -> u64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let mut x = *seed;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 29;
    x % n
}

/// Loops of lines with arbitrary origins (a few whole turns off in each
/// direction), velocities with zero components among them, and a lone point
/// or two.
fn scenario(seed: u64) -> (Vec<Vec<LoopPcurve>>, Vec<Point2>) {
    let mut s = seed;
    let velocities = [
        (1.0, 0.0),
        (0.0, 1.0),
        (0.5, -0.25),
        (-2.0, 0.0),
        (0.0, -1.0),
        (1.0, 1.0),
    ];
    let mut loops = Vec::new();
    for _ in 0..(1 + pick(&mut s, 3)) {
        let mut l = Vec::new();
        for _ in 0..(1 + pick(&mut s, 4)) {
            let o = (
                (pick(&mut s, 600) as f64 - 300.0) / 100.0 + TAU * (pick(&mut s, 7) as f64 - 3.0),
                (pick(&mut s, 600) as f64 - 300.0) / 100.0 + TAU * (pick(&mut s, 7) as f64 - 3.0),
            );
            let w = velocities[pick(&mut s, 6) as usize];
            let len = 0.1 + pick(&mut s, 40) as f64 / 20.0;
            l.push(line(o, w, len, pick(&mut s, 2) == 0));
        }
        loops.push(l);
    }
    let points = (0..pick(&mut s, 3))
        .map(|_| {
            Point2::new(
                (pick(&mut s, 600) as f64 - 300.0) / 100.0 + TAU * (pick(&mut s, 7) as f64 - 3.0),
                (pick(&mut s, 600) as f64 - 300.0) / 100.0 + TAU * (pick(&mut s, 7) as f64 - 3.0),
            )
        })
        .collect();
    (loops, points)
}

#[test]
fn swapping_u_and_v_in_the_input_and_the_slacks_swaps_them_in_the_result_bit_for_bit() {
    let slacks = [
        [Some(1e-3), Some(1e-2)],
        [Some(0.1), None],
        [None, Some(0.05)],
        [Some(1e-6), Some(1e-6)],
        [Some(0.5), Some(0.5)],
    ];
    for seed in 0..200 {
        let (loops, points) = scenario(seed);
        for slack in slacks {
            let what = format!("seed {seed}, slack {slack:?}");
            let (mut a, mut pa) = (loops.clone(), points.clone());
            let ra = place(&mut a, &mut pa, slack);
            let (mut b, mut pb) = (
                transpose_all(&loops),
                points
                    .iter()
                    .map(|p| Point2::new(p.v, p.u))
                    .collect::<Vec<_>>(),
            );
            let rb = place(&mut b, &mut pb, [slack[1], slack[0]]);
            assert_eq!(swapped(&ra), rb, "{what}: ranges");
            assert_same(&transpose_all(&a), &b, &what);
            for (p, q) in pa.iter().zip(&pb) {
                assert_eq!(
                    (p.u.to_bits(), p.v.to_bits()),
                    (q.v.to_bits(), q.u.to_bits()),
                    "{what}: points"
                );
            }
        }
    }
}

/// A rectangle from `(u0, v0)` to `(u1, v1)`, anticlockwise, exactly joined
/// (the corners are numbers that add exactly).
fn rectangle(
    u0: f64,
    v0: f64,
    u1: f64,
    v1: f64,
    shift: (f64, f64),
    reversed: bool,
) -> Vec<LoopPcurve> {
    let (a, b) = (u1 - u0, v1 - v0);
    let at = |u: f64, v: f64| (u + shift.0 * TAU, v + shift.1 * TAU);
    if !reversed {
        vec![
            line(at(u0, v0), (1.0, 0.0), a, true),
            line(at(u1, v0), (0.0, 1.0), b, true),
            line(at(u0, v1), (1.0, 0.0), a, false),
            line(at(u0, v0), (0.0, 1.0), b, false),
        ]
    } else {
        vec![
            line(at(u0, v0), (0.0, 1.0), b, true),
            line(at(u0, v1), (1.0, 0.0), a, true),
            line(at(u1, v0), (0.0, 1.0), b, false),
            line(at(u0, v0), (1.0, 0.0), a, false),
        ]
    }
}

fn low(l: &[LoopPcurve]) -> (f64, f64) {
    let mut r = (f64::INFINITY, f64::INFINITY);
    for p in l {
        let (o, w, d) = (p.pcurve.origin(), p.pcurve.velocity(), p.pcurve.domain());
        for t in [d.start(), d.end()] {
            r = (r.0.min(o.u + w.u * t), r.1.min(o.v + w.v * t));
        }
    }
    r
}

const BOTH: [Option<f64>; 2] = [Some(1e-6), Some(1e-6)];

#[test]
fn a_loop_a_whole_turn_off_in_both_directions_is_moved_in_both_independently() {
    let outer = rectangle(-1.0, -1.0, 1.0, 1.0, (0.0, 0.0), false);
    let want = {
        let mut loops = vec![
            outer.clone(),
            rectangle(-0.5, -0.5, 0.5, 0.5, (0.0, 0.0), true),
        ];
        place(&mut loops, &mut [], BOTH).unwrap();
        loops
    };
    for shift in [(3.0, -2.0), (3.0, 0.0), (0.0, -2.0), (-1.0, 1.0)] {
        let mut loops = vec![outer.clone(), rectangle(-0.5, -0.5, 0.5, 0.5, shift, true)];
        let input = loops.clone();
        let r = place(&mut loops, &mut [], BOTH).unwrap();
        assert_eq!(
            r,
            FaceExtent::new((-1.0, 1.0), (-1.0, 1.0)),
            "shift {shift:?}"
        );
        let (u, v) = low(&loops[1]);
        assert!(
            (-1.0..-1.0 + TAU).contains(&u) && (-1.0..-1.0 + TAU).contains(&v),
            "{shift:?}: {u} {v}"
        );
        for (i, (x, y)) in want[1].iter().zip(&loops[1]).enumerate() {
            let (p, q) = (x.pcurve.origin(), y.pcurve.origin());
            assert!(
                (p.u - q.u).abs() < 1e-12 && (p.v - q.v).abs() < 1e-12,
                "{shift:?}: halfedge {i}"
            );
        }
        // A direction with no turns in it is not moved at all.
        if shift.0 == 0.0 {
            for (x, y) in input[1].iter().zip(&loops[1]) {
                assert_eq!(
                    x.pcurve.origin().u.to_bits(),
                    y.pcurve.origin().u.to_bits(),
                    "{shift:?}: u"
                );
            }
        }
        if shift.1 == 0.0 {
            for (x, y) in input[1].iter().zip(&loops[1]) {
                assert_eq!(
                    x.pcurve.origin().v.to_bits(),
                    y.pcurve.origin().v.to_bits(),
                    "{shift:?}: v"
                );
            }
        }
    }
}

#[test]
fn a_hole_below_the_outer_loop_in_both_directions_is_moved_up_a_turn_in_each() {
    let mut loops = vec![
        rectangle(-1.0, -1.0, 1.0, 1.0, (0.0, 0.0), false),
        rectangle(-2.9, -3.0, -2.4, -2.5, (0.0, 0.0), true),
    ];
    place(&mut loops, &mut [], BOTH).unwrap();
    let (u, v) = low(&loops[1]);
    assert!(
        (u - (-2.9 + TAU)).abs() < 1e-12 && (v - (-3.0 + TAU)).abs() < 1e-12,
        "{u} {v}"
    );
}

#[test]
fn a_direction_with_no_slack_is_only_bounded_never_moved() {
    // The hole is a turn off in v, and v is not periodic: it stays.
    let outer = rectangle(-1.0, -1.0, 1.0, 1.0, (0.0, 0.0), false);
    let hole = rectangle(-0.5, -0.5, 0.5, 0.5, (0.0, 2.0), true);
    let mut loops = vec![outer, hole.clone()];
    let r = place(&mut loops, &mut [], [Some(1e-6), None]).unwrap();
    assert_eq!(r.u, (-1.0, 1.0));
    assert_eq!(r.v.0, -1.0);
    assert!((r.v.1 - (0.5 + 2.0 * TAU)).abs() < 1e-12, "{:?}", r.v);
    for (x, y) in hole.iter().zip(&loops[1]) {
        assert_eq!(
            x.pcurve.origin().v.to_bits(),
            y.pcurve.origin().v.to_bits(),
            "v is not moved"
        );
    }
}

#[test]
fn a_face_a_turn_in_both_directions_gets_a_turn_in_each() {
    // The torus's patch: u from -2 for a turn, v from -1 for a turn. Both
    // widths are TAU, so both ranges are exactly a turn from a grid start.
    let (u0, v0) = (-2.0, -1.0);
    let mut loops = vec![rectangle(u0, v0, u0 + TAU, v0 + TAU, (0.0, 0.0), false)];
    let extent = place(&mut loops, &mut [], BOTH).unwrap();
    assert_eq!(extent.u, (u0, u0 + TAU));
    assert_eq!(extent.v, (v0, v0 + TAU));
}
