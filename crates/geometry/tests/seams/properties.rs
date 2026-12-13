//! Properties of `place_loops`, on the cylinder and the cone: idempotence,
//! invariance under whole turns of the input, translation along the axis,
//! agreement of the cone with the cylinder, the dynamic range, and lone
//! points.

use crate::fixtures::*;
use geometry::{
    ANGLE_GRID, Cone, Curve2, Cylinder, Line2, LoopPcurve, ParameterRange, Point2, Surface,
    Vector2, place_loops,
};
use std::f64::consts::TAU;

/// The geometries every property runs on.
fn geos() -> Vec<(&'static str, Geo)> {
    vec![
        ("cylinder", cylinder(1.5)),
        ("cylinder, tilted", cylinder(3.0).with_frame(tilted())),
        ("cone", cone(2.0, 0.75)),
        ("cone, tilted", cone(1.0, 0.4).with_frame(tilted())),
    ]
}

/// Fresh edges of three faces: a patch across the seam, a full turn with a
/// window that is a turn off (4.0 is past the start 1.0; -2.0 is below it),
/// and one with two windows.
fn faces(geo: &Geo) -> Vec<(&'static str, Vec<Vec<Edge>>)> {
    vec![
        ("patch", vec![geo.patch(2.8, 3.6, 0.5, 1.5)]),
        (
            "window",
            vec![
                geo.patch(1.0, 1.0 + TAU, 0.0, 2.0),
                geo.window(4.0, 4.25, 0.5, 1.5),
            ],
        ),
        (
            "two windows",
            vec![
                geo.patch(1.0, 1.0 + TAU, 0.0, 2.0),
                geo.window(-2.0, -1.75, 0.5, 1.5),
                geo.window(3.0, 3.25, 0.25, 0.75),
            ],
        ),
    ]
}

fn bits(l: &LoopPcurve) -> [u64; 4] {
    let (o, w) = (l.pcurve.origin(), l.pcurve.velocity());
    [o.u.to_bits(), o.v.to_bits(), w.u.to_bits(), w.v.to_bits()]
}

fn assert_same_bits(a: &[Vec<LoopPcurve>], b: &[Vec<LoopPcurve>], what: &str) {
    for (la, lb) in a.iter().zip(b) {
        for (i, (x, y)) in la.iter().zip(lb).enumerate() {
            assert_eq!(bits(x), bits(y), "{what}: halfedge {i}");
            assert_eq!(x.forwards, y.forwards, "{what}: sense {i}");
            assert_eq!(x.pcurve.domain(), y.pcurve.domain(), "{what}: domain {i}");
        }
    }
}

fn assert_near(a: &[Vec<LoopPcurve>], b: &[Vec<LoopPcurve>], error: f64, what: &str) {
    for (la, lb) in a.iter().zip(b) {
        for (i, (x, y)) in la.iter().zip(lb).enumerate() {
            let (p, q) = (x.pcurve.origin(), y.pcurve.origin());
            assert!(
                (p.u - q.u).abs() <= error,
                "{what}: origin u of {i}: {} vs {}",
                p.u,
                q.u
            );
            assert!((p.v - q.v).abs() <= error, "{what}: origin v of {i}");
            let (vx, vy) = (x.pcurve.velocity(), y.pcurve.velocity());
            assert!(
                (vx.u - vy.u).abs() <= error && (vx.v - vy.v).abs() <= error,
                "{what}: velocity {i}"
            );
        }
    }
}

#[test]
fn placing_placed_loops_again_changes_nothing_bit_for_bit() {
    for (name, geo) in geos() {
        for turn in [0.0, 0.7, -1.9, 2.5] {
            let g = geo.turned(turn, 0.0);
            for (face, edges) in faces(&g) {
                let what = format!("{name}, {face}, turn {turn}");
                let surface = g.surface(tol());
                let mut loops = pcurves(&*surface, &edges);
                let first = place(&g, tol(), &mut loops, &mut []);
                let once = loops.clone();
                let second = place(&g, tol(), &mut loops, &mut []);
                assert_eq!(first, second, "{what}: range");
                assert_same_bits(&once, &loops, &what);
            }
        }
    }
}

#[test]
fn a_full_turn_face_placed_again_changes_nothing_either() {
    for (name, geo) in geos() {
        let edges = vec![geo.patch(0.0, TAU, 0.5, 1.5)];
        for turn in [0.0, 0.7, -1.9, 2.5, -0.3] {
            let g = geo.turned(turn, 0.0);
            let surface = g.surface(tol());
            let mut loops = pcurves(&*surface, &edges);
            let first = place(&g, tol(), &mut loops, &mut []);
            let once = loops.clone();
            let second = place(&g, tol(), &mut loops, &mut []);
            assert_eq!(first, second, "{name}, turn {turn}: range");
            assert_same_bits(&once, &loops, &format!("{name}, turn {turn}"));
        }
    }
}

#[test]
fn whole_turns_added_to_any_pcurve_of_the_input_give_the_same_result() {
    for (name, geo) in geos() {
        for (face, edges) in faces(&geo) {
            let surface = geo.surface(tol());
            let base = pcurves(&*surface, &edges);
            let mut want = base.clone();
            let want_range = place(&geo, tol(), &mut want, &mut []);
            // The same turns on every p-curve, then on each its own.
            for k in -3..=3_i64 {
                for each in [false, true] {
                    let what = format!("{name}, {face}, k {k}, each {each}");
                    let mut loops = base.clone();
                    let mut n = 0;
                    for l in loops.iter_mut() {
                        for p in l.iter_mut() {
                            n += 1;
                            let t = if each {
                                pick(n * 31 + (k + 3) as u64, 3)
                            } else {
                                k
                            };
                            *p = turn_origin(p, t as f64);
                        }
                    }
                    let r = place(&geo, tol(), &mut loops, &mut []);
                    assert!((r.0.0 - want_range.0.0).abs() < 1e-12, "{what}: low {r:?}");
                    assert!((r.0.1 - want_range.0.1).abs() < 1e-12, "{what}: high {r:?}");
                    assert_eq!(r.1, want_range.1, "{what}: v range");
                    assert_near(&want, &loops, 1e-12, &what);
                }
            }
        }
    }
}

#[test]
fn moving_the_frame_along_the_axis_leaves_u_unchanged() {
    for (name, geo) in geos() {
        for dz in [7.25, -300.0] {
            for (face, edges) in faces(&geo) {
                let what = format!("{name}, {face}, dz {dz}");
                let surface = geo.surface(tol());
                let mut a = pcurves(&*surface, &edges);
                let ra = place(&geo, tol(), &mut a, &mut []);
                let moved = geo.turned(0.0, dz);
                let edges2 = match face {
                    "patch" => vec![moved.patch(2.8, 3.6, 0.5, 1.5)],
                    "window" => vec![
                        moved.patch(1.0, 1.0 + TAU, 0.0, 2.0),
                        moved.window(4.0, 4.25, 0.5, 1.5),
                    ],
                    _ => vec![
                        moved.patch(1.0, 1.0 + TAU, 0.0, 2.0),
                        moved.window(-2.0, -1.75, 0.5, 1.5),
                        moved.window(3.0, 3.25, 0.25, 0.75),
                    ],
                };
                // The heights are measured from the moved frame, so the same
                // heights give the same (u, v) loops: only the model moves.
                let surface2 = moved.surface(tol());
                let mut b = pcurves(&*surface2, &edges2);
                let rb = place(&moved, tol(), &mut b, &mut []);
                assert!(
                    (ra.0.0 - rb.0.0).abs() < 1e-12 && (ra.0.1 - rb.0.1).abs() < 1e-12,
                    "{what}: u {ra:?} {rb:?}"
                );
                assert_near(&a, &b, 1e-12 * dz.abs().max(1.0), &what);
            }
        }
    }
}

#[test]
fn a_cone_whose_largest_radius_is_a_cylinders_agrees_with_it() {
    // The same (u, v) loops, with the join of the loop a fraction of the
    // slack off: the cone and the cylinder agree on which are snapped.
    let (r0, slope, top) = (1.0, 0.75_f64, 4.0);
    let half_angle = slope.atan();
    let rmax = r0 + top * half_angle.tan();
    let cone = Cone::new(
        world(),
        r0,
        half_angle,
        ParameterRange::FULL_TURN,
        range(0.0, 10.0),
        tol(),
    )
    .unwrap();
    let cyl = Cylinder::new(
        world(),
        rmax,
        ParameterRange::FULL_TURN,
        range(0.0, 10.0),
        tol(),
    )
    .unwrap();
    let slack = tol().linear() / rmax;
    for fraction in [0.0, 0.5, 0.999, 1.001, 2.0, 100.0] {
        let gap = fraction * slack;
        let build = || {
            let line = |o: (f64, f64), w: (f64, f64), len: f64, forwards: bool| LoopPcurve {
                pcurve: Line2::new(
                    Point2::new(o.0, o.1),
                    Vector2::new(w.0, w.1),
                    range(0.0, len),
                )
                .unwrap(),
                forwards,
            };
            // Bottom to the right, a ruling up the gap off, top back, a
            // ruling down.
            vec![vec![
                line((0.5, 0.0), (1.0, 0.0), 1.5, true),
                line((2.0 + gap, 0.0), (0.0, 1.0), top, true),
                line((0.5, top), (1.0, 0.0), 1.5, false),
                line((0.5 - gap, 0.0), (0.0, 1.0), top, false),
            ]]
        };
        let (mut a, mut b) = (build(), build());
        let ra = place_loops(&cone as &dyn Surface, &mut a, &mut [], tol()).unwrap();
        let rb = place_loops(&cyl as &dyn Surface, &mut b, &mut [], tol()).unwrap();
        assert_eq!(ra, rb, "gap {fraction} slack: range");
        assert_same_bits(&a, &b, &format!("gap {fraction} slack"));
        // Whether the join was snapped: inside the slack it is exact.
        let join = ends(&a[0][0]).1.u == ends(&a[0][1]).0.u;
        assert_eq!(join, fraction < 1.0, "gap {fraction} slack");
    }
}

/// Radii from 1e-3 to 1e4 with a linear tolerance of 1e-4, and the input's `u`
/// a few turns off, each p-curve by its own number.
#[test]
fn the_dynamic_range_of_radii_and_a_few_turns_of_input_u() {
    let tolerance = linear(1e-4);
    for r in [1e-3, 1e-2, 1e-1, 1.0, 1e1, 1e2, 1e3, 1e4] {
        for shape in [cylinder(r), cone(r, 0.75)] {
            for theta in [0.0, 0.7, -2.4] {
                let geo = shape.turned(theta, 0.0);
                let (z0, z1) = (0.5 * r, 1.5 * r);
                let edges = vec![shape.patch(0.0, TAU, z0, z1)];
                let surface = geo.surface(tolerance);
                let mut loops = pcurves(&*surface, &edges);
                for (i, p) in loops[0].iter_mut().enumerate() {
                    *p = turn_origin(p, pick(i as u64 + (r.log10() as i64 + 9) as u64, 5) as f64);
                }
                let what = format!("radius {r}, slope {}, turn {theta}", shape.slope);
                let (u, _) = place(&geo, tolerance, &mut loops, &mut []);
                assert_eq!((u.0 / ANGLE_GRID).fract(), 0.0, "{what}: start on the grid");
                assert_eq!(u.1, u.0 + TAU, "{what}: one turn");
                let bound = snap_bound(&geo, &edges, tolerance);
                assert_draws_edges(&geo, &edges, &loops, bound, &what);
                assert_continuous_and_inside(&loops, u, &what);
            }
        }
    }
}

/// With `u` up to 100 turns off the sums are no longer exact, so the range
/// need not be on the grid, but it is a turn to rounding and holds the face.
#[test]
fn input_u_up_to_a_hundred_turns_off_still_gives_a_turn_that_holds_the_face() {
    let tolerance = linear(1e-4);
    for r in [1e-3, 1e-1, 1.0, 1e2, 1e4] {
        for shape in [cylinder(r), cone(r, 0.75)] {
            let geo = shape.turned(0.3, 0.0);
            let edges = vec![shape.patch(0.0, TAU, 0.5 * r, 1.5 * r)];
            let surface = geo.surface(tolerance);
            for round in 0..6_u64 {
                let mut loops = pcurves(&*surface, &edges);
                for (i, p) in loops[0].iter_mut().enumerate() {
                    *p = turn_origin(p, pick(round * 10 + i as u64, 100) as f64);
                }
                let what = format!("radius {r}, slope {}, round {round}", shape.slope);
                let (u, _) = place(&geo, tolerance, &mut loops, &mut []);
                assert!(
                    ((u.1 - u.0) - TAU).abs() < 1e-12,
                    "{what}: width {}",
                    u.1 - u.0
                );
                assert!(u.0.abs() <= 7.0, "{what}: start {} is near the origin", u.0);
                let bound = snap_bound(&geo, &edges, tolerance) + 1e-12 * 628.0 * r;
                assert_draws_edges(&geo, &edges, &loops, bound, &what);
                assert_continuous_and_inside(&loops, u, &what);
            }
        }
    }
}

#[test]
fn lone_points_move_into_a_turn_from_the_lowest_u() {
    for (name, geo) in geos() {
        let edges = vec![geo.patch(2.8, 3.6, 0.5, 1.5)];
        let surface = geo.surface(tol());
        for k in -3..=3_i64 {
            let turns = k as f64 * TAU;
            // Above the face by 1.0, below it by 0.5, and (with no turns to
            // take off, where `ceil` is not at a rounding edge) exactly at
            // its lowest.
            let mut wanted = vec![(3.8, 3.8), (2.3, 2.3 + TAU)];
            if k == 0 {
                wanted.push((2.8, 2.8));
            }
            let mut loops = pcurves(&*surface, &edges);
            let mut points: Vec<Point2> = wanted
                .iter()
                .map(|&(u, _)| Point2::new(u + turns, 0.25))
                .collect();
            let (u, v) = place(&geo, tol(), &mut loops, &mut points);
            for (p, &(_, want)) in points.iter().zip(&wanted) {
                let what = format!("{name}, k {k}, point {want}");
                assert!((p.u - want).abs() < 1e-12, "{what}: moved to {}", p.u);
                assert_eq!(p.v, 0.25, "{what}: v is untouched");
                assert!(u.0 <= p.u && p.u <= u.1, "{what}: outside the range {u:?}");
                assert!(v.0 <= p.v && p.v <= v.1, "{what}: v outside {v:?}");
            }
            if k == 0 {
                assert_eq!(points[2].u, 2.8, "{name}: at the low end stays");
            }
            // The range now reaches the highest point.
            assert!(
                (u.1 - (2.3 + TAU)).abs() < 1e-12,
                "{name}, k {k}: high end {u:?}"
            );
        }
    }
}
