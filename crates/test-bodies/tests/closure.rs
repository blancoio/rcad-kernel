//! Every loop of every body closes in its face's (u, v), wherever the body is
//! placed: each p-curve ends where the next one starts.
//!
//! Where two straight p-curves meet, they meet exactly. A circle's p-curve ends
//! within rounding of its sine and cosine, so a join with a circle is held to
//! [`ARC_ULPS`] roundings of how far the circle reaches instead.

use geometry::{Circle2, Frame, Point2, Point3, Vector3};
use numeric::Tolerance;
use test_bodies::{BlindHole, TestBody, block, block_with_blind_hole, cylinder, half_cylinder};
use topology::{Body, HalfEdge, Handle, LoopBoundary};

const SEED: u64 = 0x2545_F491_4F6C_DD1D;
const CASES: usize = 200;
const DISTANCES: [f64; 6] = [0.0, 1.0, 10.0, 100.0, 1000.0, 1e4];

/// How far apart a join with a circle may be, in roundings of the furthest the
/// circle is from zero.
const ARC_ULPS: f64 = 4.0;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn vector(&mut self, reach: f64) -> [f64; 3] {
        [(); 3].map(|()| self.between(-reach, reach))
    }

    fn frame(&mut self, distance: f64, t: Tolerance) -> Option<Frame> {
        let [z, x] = [(); 2].map(|()| {
            let [a, b, c] = self.vector(1.0);
            Vector3::new(a, b, c)
        });
        let [a, b, c] = self.vector(distance);
        Frame::new(Point3::new(a, b, c), z, x, t).ok()
    }
}

/// Where a halfedge's p-curve starts and ends, the way the halfedge runs; and
/// for a circle how far it reaches from zero, for a straight one 0.
fn ends(body: &Body, handle: Handle<HalfEdge>) -> ([Point2; 2], f64) {
    let halfedge = body.halfedges().get(handle).unwrap();
    let pcurve = halfedge.pcurve().expect("a p-curve on every halfedge");
    let domain = pcurve.domain();
    let at = |t: f64| pcurve.evaluate(t).unwrap();
    let forward = body.edges().get(halfedge.edge()).unwrap().halfedge() == handle;
    let ends = if forward {
        [at(domain.start()), at(domain.end())]
    } else {
        [at(domain.end()), at(domain.start())]
    };
    let reach = pcurve.as_any().downcast_ref::<Circle2>().map_or(0.0, |c| {
        let (centre, start) = (c.centre(), c.start());
        centre.u.abs().max(centre.v.abs()) + start.u.hypot(start.v)
    });
    (ends, reach)
}

/// The joins of the body's loops: how many there are, and the first that is
/// open.
fn joins(body: &Body) -> (usize, Option<String>) {
    let mut count = 0;
    for (_, lp) in body.loops().iter() {
        let LoopBoundary::HalfEdges(first) = lp.boundary() else {
            continue;
        };
        let mut at = first;
        loop {
            let next = body.halfedges().get(at).unwrap().next();
            let ([_, end], reach) = ends(body, at);
            let ([start, _], next_reach) = ends(body, next);
            let gap = (end.u - start.u).abs().max((end.v - start.v).abs());
            let allowed = ARC_ULPS * f64::EPSILON * reach.max(next_reach);
            count += 1;
            if gap > allowed {
                let open = format!("{end:?} then {start:?}: {gap:e} apart, {allowed:e} allowed");
                return (count, Some(open));
            }
            at = next;
            if at == first {
                break;
            }
        }
    }
    (count, None)
}

fn assert_closed(what: &str, joins_each: usize, build: impl Fn(&mut Rng, &Frame) -> TestBody) {
    for distance in DISTANCES {
        let t = Tolerance::default();
        let mut rng = Rng(SEED ^ distance.to_bits());
        let mut built = 0;
        for _ in 0..CASES {
            let Some(frame) = rng.frame(distance, t) else {
                continue;
            };
            let (count, open) = joins(&build(&mut rng, &frame).body);
            assert_eq!(open, None, "{what} at {distance} mm, case {built}");
            assert_eq!(count, joins_each, "{what}: joins");
            built += 1;
        }
        assert!(built > CASES * 9 / 10, "{what}: only {built} built");
    }
}

#[test]
fn a_blocks_loops_close_wherever_it_is() {
    assert_closed("block", 24, |rng, frame| {
        let size = [(); 3].map(|()| rng.between(0.5, 60.0));
        block(size, frame, Tolerance::default()).unwrap()
    });
}

#[test]
fn a_cylinders_loops_close_wherever_it_is() {
    assert_closed("cylinder", 6, |rng, frame| {
        let (r, h) = (rng.between(0.5, 30.0), rng.between(0.5, 60.0));
        cylinder(r, h, frame, Tolerance::default()).unwrap()
    });
}

#[test]
fn a_half_cylinders_loops_close_wherever_it_is() {
    assert_closed("half-cylinder", 12, |rng, frame| {
        let (r, h) = (rng.between(0.5, 30.0), rng.between(0.5, 60.0));
        half_cylinder(r, h, frame, Tolerance::default()).unwrap()
    });
}

#[test]
fn a_blind_holes_loops_close_wherever_it_is() {
    assert_closed("blind hole", 30, |rng, frame| {
        let size = [(); 3].map(|()| rng.between(10.0, 60.0));
        let radius = rng.between(0.5, 4.0);
        let hole = BlindHole {
            centre: [
                rng.between(radius + 0.5, size[0] - radius - 0.5),
                rng.between(radius + 0.5, size[1] - radius - 0.5),
            ],
            radius,
            depth: rng.between(0.5, size[2] - 0.5),
        };
        block_with_blind_hole(size, hole, frame, Tolerance::default()).unwrap()
    });
}
