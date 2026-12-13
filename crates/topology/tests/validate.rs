//! `Body::validate` on bodies the operators can build. The only fault they
//! allow is in the positions of the vertices; `src/validate.rs` tests the rest.

use geometry::{Frame, ParameterRange, Plane, Point3, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use topology::{Body, Entity, Fault, Handle, IdSource, ValidationError, Vertex};

/// A body with a lone vertex in a shell of its own at each point.
fn scatter(points: &[Point3]) -> (Body, Vec<Handle<Vertex>>) {
    let t = Tolerance::default();
    let (z, x) = (Vector3::new(0.0, 0.0, 1.0), Vector3::new(1.0, 0.0, 0.0));
    let frame = Frame::new(Point3::new(0.0, 0.0, 0.0), z, x, t).unwrap();
    let side = ParameterRange::new(-1.0, 1.0).unwrap();
    let plane = Arc::new(Plane::new(frame, side, side, t).unwrap());
    let mut body = Body::new(IdSource::new());
    for &point in points {
        body.make_vertex_face_shell(point, plane.clone()).unwrap();
    }
    let vertices = body.vertices().iter().map(|(h, _)| h).collect();
    (body, vertices)
}

fn not_transitive(vertex: Handle<Vertex>) -> Result<(), ValidationError> {
    let fault = Fault::CoincidenceNotTransitive;
    let entity = Entity::Vertex(vertex);
    Err(ValidationError { fault, entity })
}

#[test]
fn empty_body_is_valid() {
    let body = Body::new(IdSource::new());
    assert_eq!(body.validate(Tolerance::default()), Ok(()));
}

// Coincident means strictly closer than the tolerance. Powers of two, so that
// every distance is exact.
#[test]
fn coincidence_must_be_transitive() {
    let t = Tolerance::new(0.5, 1e-11).unwrap();
    let under = 0.5_f64.next_down();
    for (middle, far, valid) in [
        // All coincident: the ends are just closer than the tolerance.
        (0.25, under, true),
        // Both are coincident with the middle, and at the tolerance apart.
        (0.25, 0.5, false),
        (0.25, 0.5_f64.next_up(), false),
        // One pair is coincident, and the third point is apart from both.
        (0.25, 0.75, true),
        (under, 1.0, true),
        // Evenly spaced at the tolerance, so nothing is coincident.
        (0.5, 1.0, true),
        // Just under, so each neighbour is.
        (under, 2.0 * under, false),
    ] {
        for axis in [
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 0.0, -1.0),
        ] {
            let at = |distance| Point3::new(0.0, 0.0, 0.0) + axis * distance;
            // The fault is at the middle one, wherever it is stored.
            let (a, b, c) = (at(0.0), at(middle), at(far));
            for (order, index) in [([a, b, c], 1), ([b, a, c], 0), ([c, a, b], 2)] {
                let (body, vertices) = scatter(&order);
                let expected = if valid {
                    Ok(())
                } else {
                    not_transitive(vertices[index])
                };
                assert_eq!(body.validate(t), expected, "{middle} {far} {axis:?}");
            }
        }
    }
}

#[test]
fn coincidence_is_checked_across_the_model_size_range() {
    let t = Tolerance::default();
    for offset in [0.0, 1.0, 1e6] {
        for (spacing, valid) in [(0.4e-5, true), (0.9e-5, false), (1.1e-5, true)] {
            let at = |i: f64| Point3::new(offset + i * spacing, offset, -offset);
            let (body, vertices) = scatter(&[at(0.0), at(1.0), at(2.0)]);
            let expected = if valid {
                Ok(())
            } else {
                not_transitive(vertices[1])
            };
            assert_eq!(body.validate(t), expected, "{offset} {spacing}");
        }
    }
}

// Coincidence is strict, so a gap of exactly the tolerance is not coincident,
// and the adjacent floats either side of it are. At large offsets the
// coordinates are rounded, so `offset + tolerance` does not give the gap
// intended. Instead the boundary is found on the stored gap: the largest
// coordinate whose gap (computed as the library computes it) is under the
// tolerance, and the next one up, which is not. Both gaps of the chain are
// searched this way, and every combination is checked against the stored gaps.
#[test]
fn coincidence_boundary_is_the_tolerance_itself() {
    let t = Tolerance::default();
    let linear = t.linear();
    let near = |gap: f64| gap.abs() < linear;
    // The coincident and the not coincident coordinate next to `base`.
    let straddle = |base: f64| {
        let mut below = base + linear;
        while below - base >= linear {
            below = below.next_down();
        }
        while below.next_up() - base < linear {
            below = below.next_up();
        }
        (below, below.next_up())
    };
    for offset in [0.0, 1.0, 1e6] {
        let (near_1, far_1) = straddle(offset);
        assert!(near(near_1 - offset) && !near(far_1 - offset), "{offset}");
        if offset == 0.0 {
            assert_eq!((near_1, far_1), (linear.next_down(), linear));
        }
        for x1 in [near_1, far_1] {
            let (near_2, far_2) = straddle(x1);
            assert!(near(near_2 - x1) && !near(far_2 - x1), "{offset} {x1:e}");
            for x2 in [near_2, far_2] {
                let (x0, at) = (offset, |x: f64| Point3::new(x, offset, -offset));
                let (gap_ab, gap_bc, gap_ac) = (x1 - x0, x2 - x1, x2 - x0);
                // A and B are coincident, and B and C, but A and C are not: the
                // fault is at B. Otherwise nothing is coincident with two others.
                let chained = near(gap_ab) && near(gap_bc) && !near(gap_ac);
                let (body, vertices) = scatter(&[at(x0), at(x1), at(x2)]);
                let expected = if chained {
                    not_transitive(vertices[1])
                } else {
                    Ok(())
                };
                assert_eq!(body.validate(t), expected, "{offset} {x1:e} {x2:e}");
            }
        }
    }
}

// Against the definition, tried on every three vertices.
#[test]
fn random_points_agree_with_checking_every_triple() {
    let t = Tolerance::new(0.5, 1e-11).unwrap();
    let mut state = 1_u64;
    let mut random = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        // Multiples of 1/8 up to 7/8, so that ties are common.
        f64::from(u8::try_from(state >> 61).unwrap()) / 8.0
    };
    let mut invalid = 0;
    for _ in 0..1000 {
        let points: Vec<_> = (0..4)
            .map(|_| Point3::new(random(), random(), random()))
            .collect();
        let near = |a: Point3, b: Point3| (a - b).length() < 0.5;
        let expected = points.iter().all(|&a| {
            points.iter().all(|&b| {
                points
                    .iter()
                    .all(|&c| !near(a, b) || !near(b, c) || near(a, c))
            })
        });
        assert_eq!(scatter(&points).0.validate(t).is_ok(), expected);
        invalid += usize::from(!expected);
    }
    assert!((100..900).contains(&invalid), "{invalid} invalid");
}
