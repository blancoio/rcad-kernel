//! Task 14b: the near-coincident corpus.
//!
//! As in numeric's `tests/degenerate.rs`, each case keeps the `exact` answer,
//! worked out here in integer arithmetic, and the `phase1` answer the kernel
//! gives now, which is what the tests assert.
//!
//! Two points are coincident when the distance between them is below the
//! linear tolerance. The kernel computes that distance in `f64`, rounding the
//! sum of squares and its square root, so right at the tolerance it can
//! answer either way. Unlike the orientation cases, this is a distance
//! against a tolerance, not a sign, so exact orientation predicates do not
//! change it. Whether phase 2 should is an open question.

use geometry::{GeometryError, Line, Point3, Surface};
use numeric::Tolerance;
use topology::{Body, Fault, IdSource};

fn tolerance() -> Tolerance {
    Tolerance::default()
}

/// `x` times 2^75, which is an integer for every coordinate here: each is at
/// least 2^-22 with 53 bits of mantissa. Fails rather than round, or than
/// let a sum of three squares overflow.
fn scaled(x: f64) -> i128 {
    let s = x * 2.0f64.powi(75);
    assert!(
        s.fract() == 0.0 && s.abs() < 2.0f64.powi(62),
        "{x} does not scale"
    );
    s as i128
}

/// Whether `p` and `q` are less than the tolerance apart, decided exactly by
/// comparing squares of integers.
fn exactly_coincident(p: Point3, q: Point3) -> bool {
    let gap = |a: f64, b: f64| scaled(a) - scaled(b);
    let (dx, dy, dz) = (gap(p.x, q.x), gap(p.y, q.y), gap(p.z, q.z));
    let tol = scaled(tolerance().linear());
    dx * dx + dy * dy + dz * dz < tol * tol
}

/// Whether the kernel finds them coincident: [`Line::between`] refuses to join
/// them, by the same test `validate()` uses.
fn kernel_coincident(p: Point3, q: Point3) -> bool {
    match Line::between(p, q, tolerance()) {
        Ok(_) => false,
        Err(GeometryError::ExtentBelowTolerance { .. }) => true,
        Err(other) => panic!("unexpected {other:?}"),
    }
}

const ORIGIN: Point3 = Point3::new(0.0, 0.0, 0.0);

/// The 3-4-5 triangle scaled to the tolerance: 6e-6 and 8e-6 as `f64` are
/// a little under their decimal values, so exactly they are less than 1e-5
/// apart. The kernel computes the distance as 1e-5, and so not coincident.
const CORNER: Point3 = Point3::new(6e-6, 8e-6, 0.0);

#[test]
fn just_under_the_tolerance_reads_as_apart() {
    let (exact, phase1) = (true, false);
    assert_eq!(exactly_coincident(ORIGIN, CORNER), exact);
    assert_eq!(kernel_coincident(ORIGIN, CORNER), phase1);
    // So a line between them is made, when exactly it is too short.
    assert!(Line::between(ORIGIN, CORNER, tolerance()).is_ok());
}

/// The exact answers agree with the kernel where it cannot round: far
/// apart, and along one axis, where the length is the coordinate itself.
#[test]
fn the_exact_test_agrees_where_the_kernel_cannot_be_wrong() {
    let tol = tolerance().linear();
    for (q, coincident) in [
        (Point3::new(1e-4, 0.0, 0.0), false),
        (Point3::new(1e-6, 1e-6, 0.0), true),
        (Point3::new(tol, 0.0, 0.0), false),
        (
            Point3::new(f64::from_bits(tol.to_bits() - 1), 0.0, 0.0),
            true,
        ),
    ] {
        assert_eq!(exactly_coincident(ORIGIN, q), coincident, "{q:?}");
        assert_eq!(kernel_coincident(ORIGIN, q), coincident, "{q:?}");
    }
}

/// A vertex halfway between the two of the 3-4-5 case is coincident with
/// both. Exactly, the two are coincident too, so the body is valid; the
/// kernel finds them apart and reports coincidence that is not transitive.
#[test]
fn a_valid_body_is_rejected_as_not_transitive() {
    let middle = Point3::new(3e-6, 4e-6, 0.0);
    let points = [ORIGIN, middle, CORNER];
    for (i, &p) in points.iter().enumerate() {
        for &q in &points[i + 1..] {
            assert!(exactly_coincident(p, q), "{p:?} {q:?}");
        }
    }

    let mut body = Body::new(IdSource::new());
    let plane: std::sync::Arc<dyn Surface + Send + Sync> = {
        use geometry::{Frame, ParameterRange, Plane, Vector3};
        let frame = Frame::new(
            ORIGIN,
            Vector3::new(0.0, 0.0, 1.0),
            Vector3::new(1.0, 0.0, 0.0),
            tolerance(),
        );
        let side = ParameterRange::new(-1.0, 1.0).unwrap();
        std::sync::Arc::new(Plane::new(frame.unwrap(), side, side, tolerance()).unwrap())
    };
    for p in points {
        body.make_vertex_face_shell(p, plane.clone()).unwrap();
    }
    let phase1 = body.validate(tolerance()).map_err(|error| error.fault);
    assert_eq!(phase1, Err(Fault::CoincidenceNotTransitive));
}

/// `dy` stepped up to 40 units in the last place either side of 8e-6, with
/// `dx` at 6e-6: `table[exact][phase1]`, false then true. Only 8e-6 itself
/// is misread; one step either side, the answer is clear of rounding.
#[test]
fn near_coincident_sweep() {
    let mut table = [[0; 2]; 2];
    for k in -40i64..=40 {
        let bits = 8e-6f64.to_bits().checked_add_signed(k).unwrap();
        let q = Point3::new(6e-6, f64::from_bits(bits), 0.0);
        let (exact, phase1) = (exactly_coincident(ORIGIN, q), kernel_coincident(ORIGIN, q));
        table[usize::from(exact)][usize::from(phase1)] += 1;
    }
    assert_eq!(table, [[40, 0], [1, 40]]);
}
