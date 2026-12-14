# Using the kernel

How to build and check a body with rcad as it stands. rcad is experimental and
its API will change. [STATUS.md](STATUS.md) says how far it
has got, and [design.md](design.md) says where it is going.

The Rust code below runs as a doctest of the `topology` crate, so `cargo test`
fails if this guide stops matching the API. The STEP example is marked `text`
here and runs as a doctest of `step` instead.

## The crates

| Crate | What it holds |
|---|---|
| `numeric` | `Tolerance`, the linear and angular tolerances every comparison uses, and the exact predicates `orient2d`, `orient3d` and `coincident`. |
| `geometry` | Points and vectors, and curves and surfaces behind the `Curve`, `Curve2` and `Surface` traits: `Line`, `Circle`, `Ellipse`, `Plane`, `Cylinder` and `Cone` in model space, and the p-curves `Line2`, `Circle2` and `Ellipse2` in a surface's `(u, v)` space. Also `curvature_mismatch`, which compares two surfaces along a boundary. See [Curvature across a boundary](#curvature-across-a-boundary). |
| `records` | Plain-data records of curves and surfaces, for saving and loading: `CurveRecord`, `Curve2Record`, `SurfaceRecord`. The shapes in `geometry` and the splines in `nurbs` have one. |
| `nurbs` | `KnotVector`, and the rational B-spline curves `NurbsCurve` (a `Curve`) and `NurbsCurve2` (a p-curve, a `Curve2`), with knot insertion, splitting, reversing, joining, restarting and knot removal, creases, lines and circles as splines (`from_line`, `from_circle` and `AngleMap`), and `NurbsSurface` (a `Surface`), with knot insertion, splitting, creases and its curves at constant `u` or `v`. See [NURBS curves](#nurbs-curves-and-p-curves) and [NURBS surfaces](#nurbs-surfaces). |
| `fit` | Fitting splines to points: `interpolate_curve` through every point and `least_squares_curve` near them on given knots, `approximate_curve` within a tolerance of them, `approximate_curves_shared` for several curves on one knot vector, and `curve_sag_bound`, all also in 2D, `grid_parameters`, `least_squares_surface` and `approximate_surface` for a grid of points, and the parts they are made of, `Parameterization`, `BandedLeastSquares` and `check_schoenberg_whitney`. See [Fitting](#fitting). |
| `construct` | Surfaces from curves. `extrude_line`, `extrude_circle` and `extrude_spline` push a profile along a direction and give a `Plane`, a `Cylinder` or a `NurbsSurface`, with the `ParameterMap` from the profile's parameter and the distance to the surface's `(u, v)`. See [Extruding a curve](#extruding-a-curve). |
| `topology` | `Body`, which owns the vertices, edges, loops, faces and shells, the Euler operators that change it, `validate()` and `validate_structure()`, and `BodyRecord` for saving and loading. |
| `step` | STEP Part 21 files: `Part21Writer`, the AP242 header and context, and `export_body`, which writes a body of planes, cylinders, lines and circles; `read`, which reads any Part 21 file into untyped instances, and `import_body`, which builds a body from one. See [Writing STEP](#writing-step) and [Reading STEP](#reading-step). |
| `kernel` | Will hold operations that build and change whole bodies. Today it holds `Report`, the change report that every operation will return, with its checker. |
| `shape-checks` | Test support: checks that a `Curve` or `Surface` keeps its contract. Never published, and not for use outside tests. |
| `test-bodies` | Test support: builds small solids, a block, a block with a blind hole, a cylinder and half a cylinder, with their counts, area and volume. Never published, and not for use outside tests. |

Units are millimetres and radians. `Tolerance::default()` is 1e-5 mm and
1e-11 rad.

## Exact predicates

`orient2d`, `orient3d` and `coincident` decide from the `f64` values they are
given exactly, with no rounding error: a fast filter answers when it is
certain, and exact arithmetic answers otherwise. They return `None` only when
a coordinate is NaN or infinite. Only the coordinates passed in can be wrong,
not the decision made from them.

`orient2d(a, b, c)` is `Sign::Positive` if `a`, `b`, `c` turn anticlockwise,
`Sign::Negative` if clockwise and `Sign::Zero` if they lie on one line.

```rust
use numeric::{Sign, orient2d};

assert_eq!(orient2d([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]), Some(Sign::Positive));
assert_eq!(orient2d([0.0, 0.0], [1.0, 0.0], [0.0, -1.0]), Some(Sign::Negative));
// Exactly collinear, though a rounded determinant is not always zero here.
assert_eq!(orient2d([0.0, 0.0], [1.0, 1.0], [3.0, 3.0]), Some(Sign::Zero));
assert_eq!(orient2d([0.0, 0.0], [1.0, 0.0], [f64::NAN, 1.0]), None);
```

`orient3d(a, b, c, d)` is the same for which side of the plane through `a`,
`b`, `c` the point `d` is on. Positive is the side that `(b - a) × (c - a)`
points to.

### Coincidence

Two points coincide when they are strictly less than the linear tolerance
apart. Exactly a tolerance apart counts as apart. `Point3::coincides_with`
decides it exactly, through `numeric::coincident`, and a point with a
coordinate that is not finite coincides with nothing, itself included.
`Line::between` and `validate()` both decide through it, so one never accepts
points the other rejects.

```rust
use geometry::Point3;
use numeric::Tolerance;

let t = Tolerance::default(); // 1e-5 mm
let origin = Point3::new(0.0, 0.0, 0.0);
// Exactly 1e-5 mm away, as far as `f64` can say: not coincident.
assert!(!origin.coincides_with(Point3::new(t.linear(), 0.0, 0.0), t));
// The next `f64` below it: coincident.
assert!(origin.coincides_with(Point3::new(t.linear().next_down(), 0.0, 0.0), t));
```

Coincidence is not transitive: `a` and `b` can coincide, and `b` and `c`,
without `a` and `c`. `validate()` rejects a vertex that coincides with two
that do not coincide with each other.

A vertex that stores a tolerance (see [Entity tolerance](#entity-tolerance))
has the session's, widened to the stored value if that is larger: its
effective tolerance. Two vertices are compared at the larger of their two
effective tolerances, strictly as above, so a pair exactly that far apart is
apart. It is the larger, not the sum, so with one tolerance throughout nothing
changes. A vertex with a stored value equal to or below the session's acts
exactly as one with none. The rule is symmetric, and it is the same for a
vertex and the end of an edge's curve, at the larger of the vertex's tolerance
and the edge's, which nothing checks yet. An edge's stored value never changes
whether two vertices coincide.

A loose vertex can make a body invalid, or a tight one valid. The transitivity
rule is the same, each pair at its own larger value: a loose vertex that
reaches two tight vertices that are apart from each other is a fault, named at
the loose one. Two loose vertices can be fine where two tight ones would not
be. Among the vertices at fault, `validate()` names the loosest first, and
among equal tolerances the first stored; with one tolerance throughout, that is
the first stored, as before. Vertices at one position with different stored
values are coincident with each other. After loosening a vertex with
`set_vertex_tolerance`, validate again.

```rust
use geometry::{Frame, ParameterRange, Plane, Point3, Surface, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use topology::{Body, Entity, Fault, IdSource};

let t = Tolerance::default(); // 1e-5 mm
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    t,
)?;
let side = ParameterRange::new(-1.0, 1.0)?;
let plane: Arc<dyn Surface + Send + Sync> =
    Arc::new(Plane::new(frame, side, side, t)?);

// Three lone vertices in a row, the ends exactly one tolerance apart.
let mut body = Body::new(IdSource::new());
for x in [0.0, 5e-6, t.linear()] {
    body.make_vertex_face_shell(Point3::new(x, 0.0, 0.0), plane.clone())?;
}
let vertices: Vec<_> = body.vertices().iter().map(|(h, _)| h).collect();

// The middle one is coincident with both ends, which are apart: a fault there.
let fault = body.validate_structure(t).unwrap_err();
assert_eq!(fault.fault, Fault::CoincidenceNotTransitive);
assert_eq!(fault.entity, Entity::Vertex(vertices[1]));

// An end loosened to 2e-5: that pair is compared at 2e-5, so the ends coincide.
body.set_vertex_tolerance(vertices[2], Some(2e-5))?;
assert!(body.validate_structure(t).is_ok());

// A loose vertex that reaches two tight ones that are apart is the fault.
let mut body = Body::new(IdSource::new());
for x in [-2e-5, 0.0, 2e-5] {
    body.make_vertex_face_shell(Point3::new(x, 0.0, 0.0), plane.clone())?;
}
let vertices: Vec<_> = body.vertices().iter().map(|(h, _)| h).collect();
assert!(body.validate_structure(t).is_ok());
body.set_vertex_tolerance(vertices[1], Some(3e-5))?;
let fault = body.validate_structure(t).unwrap_err();
assert_eq!(fault.fault, Fault::CoincidenceNotTransitive);
assert_eq!(fault.entity, Entity::Vertex(vertices[1]));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The decision is exact for the coordinates given, but those coordinates are
already rounded. Far from the origin, where neighbouring `f64` values are
farther apart than the tolerance, a gap of one tolerance cannot be stored at
all; see the dynamic range in the docs of `Tolerance`.

## Geometry

Constructors check their input and return `Result<_, GeometryError>`.
Evaluation outside a shape's domain fails, and so does a result too large for
an `f64`: you get `GeometryError::Overflow`, never a point with infinite
coordinates.

```rust
use geometry::{Curve, Line, Point3};
use numeric::Tolerance;

let t = Tolerance::default();
let line = Line::between(Point3::new(0.0, 0.0, 0.0), Point3::new(3.0, 4.0, 0.0), t)?;
// A line's parameter is distance from its start, so this one runs over [0, 5].
assert_eq!(line.domain().end(), 5.0);
assert_eq!(line.evaluate(5.0)?, Point3::new(3.0, 4.0, 0.0));
assert!(line.evaluate(6.0).is_err());
# Ok::<(), geometry::GeometryError>(())
```

An `Ellipse` has a frame and two radii, `x_radius` along the frame's x axis and
`y_radius` along its y axis. Either may be the longer, and equal radii are
still an `Ellipse`. Its parameter is the angle `u` of the circle that it
stretches, `origin + x_radius * cos(u) * x_axis + y_radius * sin(u) * y_axis`:
neither arc length, nor the direction of the point from the centre, except at
each quarter turn. A domain of one turn or less is accepted, as for a `Circle`.
Where the radii differ, an arc is refused as too short by the length of an
inscribed polygon, which is under the true length by at most about 0.1%.

An `Ellipse2` is the p-curve of an `Ellipse` on a `Plane`, or of any circle or
ellipse seen through an affine map: `centre + cos(t) * start + sin(t) * quarter`.
`start` and `quarter` need not be perpendicular, and the constructor refuses
them if the angle between them is within the angular tolerance of 0 or pi.
Saving and loading go through `Curve2Record::build(tolerance)`, which passes the
tolerance on.

`Cone::new(frame, radius, half_angle, u_domain, v_domain, tolerance)` is a cone
about the frame's z axis: `radius` is the radius at `v = 0`, `half_angle` is
between the axis and the surface, and `v` is the distance along the axis. The
radius grows with `v`, on one side of the apex only; to narrow upwards, reverse
the frame. A half-angle within the angular tolerance of 0 or of a right angle
is refused as `ConeIsCylinder` or `ConeIsPlane`, since a `Cylinder` or `Plane`
is the right shape for it. The radius may be 0, so a cone can start at its apex.
The normal at the apex, or within the linear tolerance of it, is
`GeometryError::UndefinedNormal`, not a guess.

```rust
use geometry::{Cone, Frame, GeometryError, ParameterRange, Point3, Surface, Vector3};
use numeric::Tolerance;

let t = Tolerance::default();
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    t,
)?;
// Radius 2 at v = 0, widening at 45 degrees, from v = 0 to v = 3.
let cone = Cone::new(
    frame,
    2.0,
    std::f64::consts::FRAC_PI_4,
    ParameterRange::new(0.0, std::f64::consts::TAU)?,
    ParameterRange::new(0.0, 3.0)?,
    t,
)?;
assert!((cone.radius_at(3.0)? - 5.0).abs() < 1e-12);
let p = cone.evaluate(0.0, 3.0)?;
assert!((p.x - 5.0).abs() < 1e-12 && p.z == 3.0);

// A cone that starts at its apex has no normal there.
let apex = Cone::new(
    frame,
    0.0,
    std::f64::consts::FRAC_PI_4,
    ParameterRange::new(0.0, std::f64::consts::TAU)?,
    ParameterRange::new(0.0, 3.0)?,
    t,
)?;
assert!(matches!(apex.normal(0.0, 0.0), Err(GeometryError::UndefinedNormal { .. })));
# Ok::<(), geometry::GeometryError>(())
```

### Curvature across a boundary

`curvature_mismatch` takes two surfaces that meet along a boundary, and gives
the largest difference between their normal curvatures at sample points, in
1/mm. Each side is a `BoundarySide`: the surface, the boundary as a path in its
parameter space, the side of the path that the surface is used on, and the
scale for the undefined-normal rule. The two paths share one parameter, as the
p-curves of an edge do.

```rust
use geometry::{
    BoundarySide, Cylinder, Frame, Line2, NormalScale, ParameterRange, PathSide, Plane, Point2,
    Point3, Vector2, Vector3, curvature_mismatch,
};
use numeric::Tolerance;

let t = Tolerance::default();
let x = Vector3::new(1.0, 0.0, 0.0);
let z = Vector3::new(0.0, 0.0, 1.0);
let length = ParameterRange::new(0.0, 10.0)?;
let width = ParameterRange::new(-1.0, 1.0)?;

// A cylinder of radius 4, and the plane that touches it along (4, 0, z).
let cylinder = Cylinder::new(Frame::new(Point3::new(0.0, 0.0, 0.0), z, x, t)?, 4.0, width, length, t)?;
let plane = Plane::new(Frame::new(Point3::new(4.0, 0.0, 0.0), x, z, t)?, length, width, t)?;

// That line on each. Both run up, with z as the parameter.
let on_cylinder = Line2::new(Point2::new(0.0, 0.0), Vector2::new(0.0, 1.0), length)?;
let on_plane = Line2::new(Point2::new(0.0, 0.0), Vector2::new(1.0, 0.0), length)?;

// The cylinder is used on the side of +u, to the right of its path, and the
// plane on the side of +v, to the left of its path. The plane's v runs
// along -y, so the two carry on from each other.
let a = BoundarySide {
    surface: &cylinder,
    path: &on_cylinder,
    interior: PathSide::Right,
    scale: NormalScale::new(4.0, 4.0, 1.0)?,
};
let b = BoundarySide {
    surface: &plane,
    path: &on_plane,
    interior: PathSide::Left,
    scale: NormalScale::new(4.0, 1.0, 1.0)?,
};
let found = curvature_mismatch(&a, &b, length, 16, t)?;

// Across the line the cylinder bends by 1/4 and the plane not at all.
let worst = found.worst.expect("a normal exists all along this line");
assert!((worst.value - 0.25).abs() < 1e-12);
assert_eq!((found.compared, found.skipped), (16, 0));
# Ok::<(), geometry::GeometryError>(())
```

- **It is a sampled maximum,** so it can be too small. The boundary is cut where
  a path has a break or crosses a break of its surface, and each piece gets the
  given number of samples.
- **It does not check the normals.** Zero is G2 only where the normals match
  too. Two faces of a box give 0 at their edge.
- **`worst` is `None`** where no sample could be compared, as along a side that is
  collapsed to a point. That is not a match.
- **A gap** of the linear tolerance or more is `GeometryError::BoundaryGap`.
- **Rounding sets a floor.** Nearly flat surfaces far from the origin do not give
  exactly 0: allow about `1e-15 * (distance from the origin + size) / size^2`, with
  `size` the patch's.

`NormalCurvatures` gives the curvatures of one surface at one point, along a
direction, across it, and the twist.

## NURBS curves and p-curves

`nurbs` holds rational B-spline curves. `KnotVector::new(degree, knots)` checks
the knots: degree 1 to `MAX_DEGREE` (25), non-decreasing, clamped (the first
and last `degree + 1` knots are equal), and no interior knot repeated more than
`degree` times. A curve is a knot vector with one control point and one
strictly positive weight per basis function. Points are kept as given, not
multiplied by their weights.

`NurbsCurve` is a model-space `Curve`. `NurbsCurve2` is the same curve in a
surface's `(u, v)` space, a p-curve, and is a `Curve2`. They are separate
types, so a p-curve cannot be passed where a model-space curve is expected.
Both list every distinct interior knot as a break, with one-sided derivatives
on each side of it.

```rust
use geometry::{Curve, Curve2, Point2, Point3};
use nurbs::{KnotVector, NurbsCurve, NurbsCurve2};

// A quarter of the unit circle: a rational quadratic with one span.
let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?;
let quarter = NurbsCurve::new(
    knots,
    vec![
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(1.0, 1.0, 0.0),
        Point3::new(0.0, 1.0, 0.0),
    ],
    vec![1.0, std::f64::consts::FRAC_1_SQRT_2, 1.0],
)?;
let p = quarter.point_at(0.5)?;
assert!((p.x.hypot(p.y) - 1.0).abs() < 1e-15);
// Through the trait it can be an edge's curve. Outside the domain it fails.
assert!(quarter.evaluate(2.0).is_err());
assert!(Curve::breaks(&quarter).is_empty());

// A p-curve: from (0, 0) to (2, 0), bulging up in v.
let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?;
let pcurve = NurbsCurve2::new(
    knots,
    vec![Point2::new(0.0, 0.0), Point2::new(1.0, 2.0), Point2::new(2.0, 0.0)],
    vec![1.0; 3],
)?;
assert_eq!(pcurve.point_at(0.5)?, Point2::new(1.0, 1.0));
# Ok::<(), Box<dyn std::error::Error>>(())
```

A curve with a zero or negative weight, or the wrong number of points, is
refused with a `NurbsError`.

Both can be held by a `Body`, as `Arc<dyn Curve>` or `Arc<dyn Curve2>`.
`validate()` skips the winding of a loop with a NURBS p-curve (see
[Checking a body](#checking-a-body)). Both have records, so a body that holds
one can be saved (see [Saving and loading](#saving-and-loading)). `export_body`
cannot write an edge on a `NurbsCurve` yet (see [Writing STEP](#writing-step)).

### Inserting knots

`insert_knot(u, times)` returns the same curve with `u` added to its knots
`times` times, and `times` more control points to describe it. The shape,
parameter and derivatives stay as they were, to within rounding. `u` must be
strictly inside the domain, and a knot can be there at most `degree` times.
The new knot is a break.

```rust
use geometry::{Curve2, Point2};
use nurbs::{KnotVector, NurbsCurve2};

let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?;
let pcurve = NurbsCurve2::new(
    knots,
    vec![Point2::new(0.0, 0.0), Point2::new(1.0, 2.0), Point2::new(2.0, 0.0)],
    vec![1.0; 3],
)?;
let finer = pcurve.insert_knot(0.25, 1)?;
assert_eq!(finer.control_points().len(), 4);
assert_eq!(Curve2::breaks(&finer), vec![0.25]);
let (a, b) = (pcurve.point_at(0.6)?, finer.point_at(0.6)?);
assert!((a.u - b.u).abs() < 1e-14 && (a.v - b.v).abs() < 1e-14);
// An end of the domain is not inside it, and 0.25 is there once already,
// so twice more would make three, above the degree.
assert!(pcurve.insert_knot(0.0, 1).is_err());
assert!(finer.insert_knot(0.25, 2).is_err());
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Splitting, restricting and unclamped knots

- `split(u)` returns the parts before and after `u`. They share the control
  point at `u` exactly.
- `restrict(range)` returns the part over `range`. There is no separate trim:
  the result's own domain is the range.
- `from_unclamped(degree, knots, points, weights)` makes a curve from any
  non-decreasing knots, such as uniform or periodic ones, which
  `KnotVector::new` refuses.

All three keep the parameter, so a piece has the same point at the same `u` as
the whole curve, to within rounding.

```rust
use geometry::{ParameterRange, Point3};
use nurbs::NurbsCurve;

// A uniform cubic: defined from knot 3 to knot 5.
let curve = NurbsCurve::from_unclamped(
    3,
    (0..9).map(f64::from).collect(),
    vec![
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(1.0, 2.0, 0.0),
        Point3::new(3.0, 2.0, 0.0),
        Point3::new(4.0, 0.0, 0.0),
        Point3::new(6.0, 0.0, 0.0),
    ],
    vec![1.0; 5],
)?;
assert_eq!(curve.domain(), ParameterRange::new(3.0, 5.0)?);

let (before, after) = curve.split(4.5)?;
assert_eq!(before.control_points().last(), after.control_points().first());
let middle = curve.restrict(ParameterRange::new(3.5, 4.5)?)?;
let gap = (middle.point_at(4.0)? - curve.point_at(4.0)?).length();
assert!(gap < 1e-14);
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Lines and circles as splines

`NurbsCurve::from_line` and `NurbsCurve::from_circle` give the spline with the
same points and the same domain. For an edge on a planar face, use
`from_line_on_plane` or `from_circle_on_plane`, which also give the p-curve.
It has the curve's knots and weights, and the same point at each parameter.

A line keeps its parameter. A circle's spline does not have the angle as its
parameter, since no rational curve can. `AngleMap` gives one from the other.
They agree where arcs meet and in the middle of each arc, and differ by at most
0.0161 rad elsewhere.

```rust
use geometry::{Circle, Curve, Frame, ParameterRange, Point3, Vector3};
use nurbs::{AngleMap, NurbsCurve};
use numeric::Tolerance;

let tolerance = Tolerance::default();
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    tolerance,
)?;
let circle = Circle::new(frame, 50.0, ParameterRange::new(0.0, 3.0)?, tolerance)?;
let (curve, pcurve) = NurbsCurve::from_circle_on_plane(&circle, &frame, tolerance)?;

// 3 rad is more than a quarter turn and less than two, so there are two arcs.
let map = AngleMap::from_circle(&circle);
assert_eq!(map.joins(), [0.0, 1.5, 3.0]);
assert_eq!(map.angle_at(1.5)?, 1.5);

// Between joins, the spline's point at 0.3 is the circle's at another angle.
let point = curve.point_at(0.3)?;
let angle = map.angle_at(0.3)?;
assert!((point - circle.evaluate(angle)?).length() < 1e-12);
assert!((point - circle.evaluate(0.3)?).length() > 0.5);
assert!((map.parameter_at(angle)? - 0.3).abs() < 1e-14);

// This plane is the model's xy plane, so the p-curve's (u, v) is (x, y).
let flat = pcurve.point_at(0.3)?;
assert!((flat.u - point.x).abs() < 1e-12 && (flat.v - point.y).abs() < 1e-12);
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Reversing a curve

`reversed()` runs a curve or p-curve the other way over the same domain
`[a, b]`: the new curve at `t` is the old one at `a + b - t`. The end knots are
copied; every other knot `k` becomes `(a + b) - k`, rounded. Two knots so close
that rounding would swap or merge them give `NurbsError::KnotsCollide`.

### Joining two curves

`first.join(&next, tolerance)` makes one curve of two of the same degree whose
ends meet: `next`'s start must be closer than `tolerance.linear()` to
`first`'s end, or the call gives `NurbsError::JoinGap` with the distance. The
result keeps `first`'s parameter and moves `next`'s to follow it; the join
point is `first`'s, and `next`'s weights are scaled to meet it. A p-curve has
no tolerance: `NurbsCurve2::join` needs the two points to be equal.

### Moving the start of a closed curve

`curve.with_start(start, tolerance)` gives the same closed curve starting at
the point now at `start`, over the same domain. It is a split at `start` and a
join the other way round, so the old start stays as a knot of multiplicity
`degree`. It is refused if the ends are not within `tolerance.linear()`
(`NotClosed`), or if the curve has a corner at its old start of at least
`tolerance.angular()` (`Crease`), since that corner would then be inside the
curve. A `start` at either end of the domain gives an exact copy.

### Removing knots

`remove_knot(u, times, max_error)` takes the knot `u` out up to `times` times,
as many as keep the curve within `max_error` of the original at every
parameter. It returns the new curve and a `KnotRemoval`: how many copies came
out, and a bound on the change, which is a distance for weighted curves too.
The bound includes a small allowance for rounding, so a limit of 0 removes
nothing. `f64::INFINITY` removes every copy that can come out. Nothing coming
out is not an error. Only a `u` outside the domain, or a negative or NaN limit,
is. Many copies at a high degree lose digits, and the bound says so.

```rust
use geometry::{Curve2, Point2};
use nurbs::{KnotVector, NurbsCurve2};

let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?;
let pcurve = NurbsCurve2::new(
    knots,
    vec![Point2::new(0.0, 0.0), Point2::new(1.0, 2.0), Point2::new(2.0, 0.0)],
    vec![1.0; 3],
)?;
// A knot that was just inserted comes out again, with a tiny bound.
let finer = pcurve.insert_knot(0.25, 1)?;
let (back, removal) = finer.remove_knot(0.25, 1, 1e-9)?;
assert_eq!(removal.removed, 1);
assert!(removal.bound < 1e-9);
assert_eq!(back.control_points().len(), 3);
// A knot that is a real feature stays unless the limit allows it.
let bent = NurbsCurve2::new(
    KnotVector::new(1, vec![0.0, 0.0, 1.0, 2.0, 2.0])?,
    vec![Point2::new(0.0, 0.0), Point2::new(1.0, 1.0), Point2::new(2.0, 0.0)],
    vec![1.0; 3],
)?;
assert_eq!(bent.remove_knot(1.0, 1, 0.5)?.1.removed, 0);
assert_eq!(bent.remove_knot(1.0, 1, 1.5)?.1.removed, 1);
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Raising the degree

`elevate_degree()` gives the same curve with the degree one higher, and a
`DegreeElevation` with a bound on the change. Each distinct interior knot is
there once more, so the continuity is kept, and the domain, the end points and
the end weights are kept exactly. It fails with `InvalidDegree` if the new
degree would be above `MAX_DEGREE`, with `WeightsTooFarApart` if the weights
span too wide a range, and with `ElevationFailed` if rounding stops an added
copy of a knot from coming out again. The route splits the curve into Bezier
pieces, raises each and takes the added knots out again, so the bound grows
with the degree and the number of interior knots: about 1e-4 of the curve's
size at degree 8 with 10 knots, and large, or `ElevationFailed` with uneven
weights, at degree 12 and above with several knots. Read the bound, and raise
by one degree at a time, adding the bounds.

```rust
use geometry::{Curve2, Point2};
use nurbs::{KnotVector, NurbsCurve2};

let knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 2.0, 2.0])?;
let polyline = NurbsCurve2::new(
    knots,
    vec![Point2::new(0.0, 0.0), Point2::new(1.0, 1.0), Point2::new(2.0, 0.0)],
    vec![1.0; 3],
)?;
let (quadratic, elevation) = polyline.elevate_degree()?;
assert_eq!(quadratic.knots().degree(), 2);
assert!(elevation.bound < 1e-12);
# Ok::<(), Box<dyn std::error::Error>>(())
```

### Creases

`find_creases(&curve, crease_angle, tolerance)` lists the breaks of a curve,
ascending, where the tangents on the two sides meet at `crease_angle` or more,
each as a `Crease { parameter, angle }`. An angle strictly under the crease
angle is smooth; at it, or over it, is a crease; a full reversal (pi) is a
crease at every valid angle. The crease angle is a plain `f64` in `(0, pi]`
(`CreaseError::InvalidAngle` otherwise), usually `tolerance.angular()`.
`curve.split_at_creases(crease_angle, tolerance)` cuts the curve there and
returns the pieces in order, each over its own part of the original parameter.
`angle_between(a, b)` and `break_angle(&curve, u, tolerance)` give the angle
itself, accurate near 0 and near pi.

Only the breaks a curve lists are tested, so a cusp inside one polynomial piece
is not found; a knot at the cusp makes it a break. Rounding in stored control
points can make a smooth join look creased at the default angle, for example a
small circle far from the origin: such data needs a larger crease angle.

```rust
use geometry::Point3;
use nurbs::{KnotVector, NurbsCurve, find_creases};
use numeric::Tolerance;

// An L: two straight spans meeting at a right angle.
let knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 2.0, 2.0])?;
let corner = NurbsCurve::new(
    knots,
    vec![
        Point3::new(0.0, 0.0, 0.0),
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(1.0, 1.0, 0.0),
    ],
    vec![1.0; 3],
)?;
let tol = Tolerance::default();
let creases = find_creases(&corner, tol.angular(), tol)?;
assert_eq!(creases.len(), 1);
assert_eq!(creases[0].parameter, 1.0);
assert_eq!(corner.split_at_creases(tol.angular(), tol)?.len(), 2);
# Ok::<(), Box<dyn std::error::Error>>(())
```

For a surface, `find_surface_creases(&surface, crease_angle, &scale, tolerance)`
tests its `u` and `v` break lines. A line is sampled 8 times per span between
the breaks of the other parameter (`CREASE_SAMPLES_PER_SPAN`), and the angle
is the largest between the unit normals on the two sides; a crease that falls
between samples is not seen. It is the normals that count, so a break that only
shears the parameters of a smooth surface is no crease. A sample whose normal
is undefined (`scale` and `tolerance.linear()` decide, as for a surface's
normal) is left out and counted in `skipped`. Each `SurfaceCrease` names the
direction, the parameter of the line, the angle, and where along it the angle
was first met.

`surface.split_at_creases(crease_angle, &scale, tolerance)` cuts along every
crease it finds, and returns `out[i][j]`: strip `i` in `u`, piece `j` of it in
`v`. A crease that covers only part of its line cuts along the whole line, so
that every piece is a rectangle in the parameters. `split_at_u(u)` and
`split_at_v(v)` make one cut, and the two parts share a row of control points.

## NURBS surfaces

`NurbsSurface` is a rational tensor-product B-spline surface in model space,
with its own knot vector in `u` and in `v`. Give it the two knot vectors, the
control net and one strictly positive weight per control point. Point `(i, j)`
is at index `i * nv + j`, so `v` runs fastest. Only the number of points is
checked, so a net given with `u` and `v` exchanged is not noticed. Weights of
any positive finite size work.

It is a `Surface`: every distinct interior knot is a break, partials of any
order up to 16 are available, and the bounding box is the box of the control
points. `normal` is the unit vector along `S_u x S_v`. Where either partial is
zero, or the two are nearly parallel, it fails with `UndefinedNormal`. That is
a statement about the numbers, not a modelling decision: whether a face is
degenerate within a tolerance is `checked_normal`.

```rust
use geometry::{Point3, Surface, Vector3};
use nurbs::{KnotVector, NurbsSurface};

// A quarter cylinder of radius 1 and height 2: a quarter circle in u,
// a straight line in v.
let u_knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?;
let v_knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0])?;
let w = std::f64::consts::FRAC_1_SQRT_2;
let cylinder = NurbsSurface::new(
    u_knots,
    v_knots,
    vec![
        Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 0.0, 2.0),
        Point3::new(1.0, 1.0, 0.0), Point3::new(1.0, 1.0, 2.0),
        Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 1.0, 2.0),
    ],
    vec![1.0, 1.0, w, w, 1.0, 1.0],
)?;

// The corners are control points, and the middle is on the cylinder.
assert_eq!(cylinder.point_at(0.0, 1.0)?, Point3::new(1.0, 0.0, 2.0));
let p = cylinder.point_at(0.5, 0.5)?;
assert!((p.x.hypot(p.y) - 1.0).abs() < 1e-15);
assert!((p.z - 1.0).abs() < 1e-15);

// The normal at u = 0 points away from the axis.
let n = cylinder.normal(0.0, 0.5)?;
assert!((n - Vector3::new(1.0, 0.0, 0.0)).length() < 1e-15);

// S_v is the line's direction, 2 along z.
let d = cylinder.derivatives(0.5, 0.5, 1)?;
assert!((d.get(0, 1).unwrap() - Vector3::new(0.0, 0.0, 2.0)).length() < 1e-15);
// Outside the domain it fails.
assert!(cylinder.point_at(1.5, 0.0).is_err());
# Ok::<(), Box<dyn std::error::Error>>(())
```

A `NurbsSurface` can be a face's surface in a `Body`, and has a record, so the
body can be saved (see [Saving and loading](#saving-and-loading)). `export_body`
cannot write it yet.

### Knots and curves of a surface

`insert_knot_u(u, times)` returns the same surface with `u` added to its `u`
knots `times` times, and as many more rows of control points. The shape,
parameters and partials stay as they were, to within rounding. As for a curve,
`u` must be strictly inside the domain, and a knot can be there at most as many
times as the degree. `insert_knot_v` does the same in `v`.

`curve_at_u(u)` is the curve `v -> S(u, v)`, a `NurbsCurve` with the surface's
`v` knots, and `curve_at_v(v)` is the curve `u -> S(u, v)`. The ends of the
domain are allowed, and give the side of the control net bit for bit. A side
that is collapsed to a point gives a curve that stays at that point.

```rust
use geometry::Point3;
use nurbs::{KnotVector, NurbsSurface};

// The quarter cylinder again: radius 1, height 2.
let w = std::f64::consts::FRAC_1_SQRT_2;
let cylinder = NurbsSurface::new(
    KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?,
    KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0])?,
    vec![
        Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 0.0, 2.0),
        Point3::new(1.0, 1.0, 0.0), Point3::new(1.0, 1.0, 2.0),
        Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, 1.0, 2.0),
    ],
    vec![1.0, 1.0, w, w, 1.0, 1.0],
)?;

// One more row of two control points, and the same surface.
let finer = cylinder.insert_knot_u(0.25, 1)?;
assert_eq!(finer.control_points().len(), 8);
assert_eq!(finer.v_knots(), cylinder.v_knots());
let (a, b) = (cylinder.point_at(0.6, 0.5)?, finer.point_at(0.6, 0.5)?);
assert!((a - b).length() < 1e-14);

// Halfway up is a quarter circle in the plane z = 1.
let arc = cylinder.curve_at_v(0.5)?;
assert_eq!(arc.knots(), cylinder.u_knots());
let p = arc.point_at(0.3)?;
assert!((p.x.hypot(p.y) - 1.0).abs() < 1e-14);
assert!((p.z - 1.0).abs() < 1e-14);

// At an end of the domain it is the side of the net.
let side = cylinder.curve_at_u(0.0)?;
assert_eq!(side.control_points(), &cylinder.control_points()[..2]);

// A knot cannot go in at an end, and a curve cannot be outside.
assert!(cylinder.insert_knot_u(0.0, 1).is_err());
assert!(cylinder.curve_at_u(1.5).is_err());
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Fitting

`interpolate_curve` gives the curve of a chosen degree through every point, with
optional derivatives at its ends. `interpolate_curve_2d` does the same in a
surface's `(u, v)`.

```rust
use fit::{Parameterization, interpolate_curve};
use geometry::{Point3, Vector3};

let points = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(2.0, 1.5, 0.0),
    Point3::new(3.0, 1.0, 0.0),
    Point3::new(4.0, 0.0, 0.0),
];
let params = Parameterization::default().parameters(&points)?;
// A cubic that leaves the first point along (1, 1, 0).
let start = [Vector3::new(4.0, 4.0, 0.0)];
let curve = interpolate_curve(3, &params, &points, &start, &[])?;
for (p, &t) in points.iter().zip(&params) {
    assert!((curve.point_at(t)? - *p).length() < 1e-11);
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

Each coordinate is met to `INTERPOLATION_RESIDUAL_MAX`, 1e-12 of the size of the
data in it. If the parameters are too uneven for that, it is
`FitError::NotInterpolated`, not a curve that misses. `interpolation_knots` and
`interpolate_control_points` are the two steps on their own, for rows of any
number of coordinates, such as weighted points.

`least_squares_curve` gives the curve on your knots that is nearest to your
points, and `least_squares_curve_2d` does the same in a surface's `(u, v)`. Each
end is free, or fixed to a position and any number of derivatives up to the
degree. The curve approximates the points and need not go through them.

```rust
use fit::{EndCondition, Parameterization, least_squares_curve};
use geometry::{Point3, Vector3};
use nurbs::KnotVector;

let points = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(2.0, 1.5, 0.0),
    Point3::new(3.0, 1.0, 0.0),
    Point3::new(4.0, 0.0, 0.0),
];
let params = Parameterization::default().parameters(&points)?;
let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0])?;

// Start at the first point, leaving along (1, 1, 0), and end at the last point.
let start = EndCondition::Fixed {
    position: points[0],
    derivatives: &[Vector3::new(4.0, 4.0, 0.0)],
};
let end = EndCondition::Fixed {
    position: points[4],
    derivatives: &[],
};
let curve = least_squares_curve(knots, &params, &points, start, end)?;
assert_eq!(curve.point_at(0.0)?, points[0]);
assert_eq!(curve.point_at(1.0)?, points[4]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

A derivative is with respect to the parameter, so its length matters.

`approximate_curve` chooses the knots too. It adds them one at a time, in the
span of the worst point, until the curve is within a `FitTolerance` of every
point. `approximate_curve_2d` does the same in a surface's `(u, v)`.

```rust
use fit::{ApproximationLimits, EndCondition, FitTolerance, approximate_curve};
use geometry::Point3;

// 41 points on half a circle of radius 10, with the angle as the parameter.
let params: Vec<f64> = (0..=40)
    .map(|i| f64::from(i) / 40.0 * std::f64::consts::PI)
    .collect();
let points: Vec<Point3> = params
    .iter()
    .map(|a| Point3::new(10.0 * a.cos(), 10.0 * a.sin(), 0.0))
    .collect();
let limits = ApproximationLimits {
    tolerance: FitTolerance::new(1e-3)?,
    max_interior_knots: 10,
};
let free = EndCondition::Free;
let fit = approximate_curve(3, &params, &points, free, free, limits)?;
assert!(fit.max_residual <= 1e-3);
for (p, &t) in points.iter().zip(&params) {
    assert!((fit.curve.point_at(t)? - *p).length() < 1.001e-3);
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

If the tolerance cannot be met, the error is `FitError::ToleranceNotMet`, with
the reason and the largest distance that was left.

`approximate_curves_shared` fits several curves on one knot vector, each to its
own points, and `approximate_curves_shared_2d` does so in `(u, v)`. All must
start at one parameter and end at one parameter.

```rust
use fit::{ApproximationLimits, EndCondition, FitTolerance, PointSet3, approximate_curves_shared};
use geometry::Point3;

// Two lines with a corner each, at 1/4 and at 3/4.
let params: Vec<f64> = (0..=8).map(|i| f64::from(i) / 8.0).collect();
let [low, high] = [0.25, 0.75].map(|corner| -> Vec<Point3> {
    let point = |&t: &f64| Point3::new(t, (t - corner).abs(), corner);
    params.iter().map(point).collect()
});
let sets = [&low, &high].map(|points| PointSet3 {
    parameters: &params,
    points,
    start: EndCondition::Free,
    end: EndCondition::Free,
});
let limits = ApproximationLimits {
    tolerance: FitTolerance::new(1e-9)?,
    max_interior_knots: 7,
};
let fit = approximate_curves_shared(1, &sets, limits)?;
assert!(fit.max_residual <= 1e-9);
assert_eq!(fit.curves[0].knots(), fit.curves[1].knots());
# Ok::<(), Box<dyn std::error::Error>>(())
```

The tolerance is about the points only. `curve_sag_bound` bounds how far the
curve strays from the straight lines between them, and `curve_sag_bound_2d` does
so in `(u, v)`.

```rust
use fit::curve_sag_bound;
use geometry::Point3;
use nurbs::{KnotVector, NurbsCurve};

// A parabola from (0, 0, 0) to (2, 0, 0) that rises to y = 1.
let points = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(2.0, 0.0, 0.0),
];
let control = vec![points[0], Point3::new(1.0, 2.0, 0.0), points[2]];
let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0])?;
let curve = NurbsCurve::new(knots, control, vec![1.0; 3])?;
// It is at most 0.177 from the two lines. The bound is twice that.
let bound = curve_sag_bound(&curve, &[0.0, 0.5, 1.0], &points)?;
assert!((bound - 0.125_f64.sqrt()).abs() < 1e-15);
# Ok::<(), Box<dyn std::error::Error>>(())
```

`least_squares_control_points` is the same fit for rows of any number of
coordinates. The parts it is made of are public too. This uses them by hand for
a quadratic with both ends free.

- `Parameterization` gives the points their parameters in `[0, 1]`. The default
  is centripetal; `UNIFORM`, `CHORD_LENGTH` and `Parameterization::new(a)`
  for an exponent `a` in `[0, 1]` are the others. A point equal to the one
  before it is an error.
- `check_schoenberg_whitney` says whether the parameters can determine a spline
  on the knots, and names a basis function that has no data if not.
- `KnotVector::basis_functions(t)` gives the `degree + 1` basis values at `t`
  and the index of the first control point they belong to.
- `BandedLeastSquares::<K>` takes one row per point, with `K` coordinates on
  the right. Add the rows in order of increasing parameter.
  `solve()` refuses a nearly singular system with
  `FitError::RankDeficient` instead of returning a bad answer.

```rust
use fit::{BandedLeastSquares, Parameterization, check_schoenberg_whitney};
use geometry::Point3;
use nurbs::{KnotVector, NurbsCurve};

let points = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(2.0, 1.5, 0.0),
    Point3::new(3.0, 1.0, 0.0),
    Point3::new(4.0, 0.0, 0.0),
];
let params = Parameterization::default().parameters(&points)?;
// Four control points, one interior knot.
let knots = KnotVector::new(2, vec![0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0])?;
check_schoenberg_whitney(&knots, &params)?;

let n = knots.control_point_count();
let mut system = BandedLeastSquares::<3>::new(n, knots.degree() + 1)?;
for (p, &t) in points.iter().zip(&params) {
    let basis = knots.basis_functions(t)?;
    system.add_row(basis.first(), &basis.values, [p.x, p.y, p.z])?;
}
let solution = system.solve()?;
let control = solution
    .coefficients
    .iter()
    .map(|c| Point3::new(c[0], c[1], c[2]))
    .collect();
let curve = NurbsCurve::new(knots, control, vec![1.0; n])?;
// The curve passes within 0.2 of every point.
for (p, &t) in points.iter().zip(&params) {
    assert!((curve.point_at(t)? - *p).length() < 0.2);
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

`FitTolerance` is how far a fit may lie from its data. It is its own type, not
`numeric::Tolerance`, since fitting closely and deciding that two points are
one are different questions.

### Surfaces from a grid of points

A grid is a flat list of points, with the point at `u` index `k` and `v` index
`l` at `k * v_count + l`, so `v` runs fastest, as in a control net.
`grid_parameters` gives it one list of parameters in each direction. A step from
one line of points to the next counts as its length (to the power of the
`Parameterization`'s exponent), summed over the lines. A side that is one point,
such as a pole, is accepted.

```rust
use fit::{Parameterization, grid_parameters};
use geometry::Point3;

// Three lines of four points: x = 0, 1, 4 along u and y = 0, 1, 2, 4 along v.
let mut points = Vec::new();
for x in [0.0, 1.0, 4.0] {
    for y in [0.0, 1.0, 2.0, 4.0] {
        points.push(Point3::new(x, y, 0.0));
    }
}
let t = grid_parameters(&points, 3, 4, Parameterization::CHORD_LENGTH)?;
assert_eq!(t.u, [0.0, 0.25, 1.0]);
assert_eq!(t.v, [0.0, 0.25, 0.5, 1.0]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

`least_squares_surface` gives the surface on given knots that is nearest to the
points. No boundary is fixed, so its corners are near the grid's, not on them.
An error about the parameters of one direction names it.

```rust
use fit::least_squares_surface;
use geometry::Point3;
use nurbs::KnotVector;

// Seven by seven points of the saddle z = x y, with x and y as parameters.
let t: Vec<f64> = (0..7).map(|i| f64::from(i) / 6.0).collect();
let mut points = Vec::new();
for &x in &t {
    for &y in &t {
        points.push(Point3::new(x, y, x * y));
    }
}
// Degree 1 both ways holds it exactly. The knot at 1/2 is not needed.
let u_knots = KnotVector::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0])?;
let v_knots = KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0])?;
let surface = least_squares_surface(u_knots, v_knots, &t, &t, &points)?;
assert_eq!(surface.control_points().len(), 6);
let p = surface.point_at(0.3, 0.8)?;
assert!((p - Point3::new(0.3, 0.8, 0.24)).length() < 1e-14);
# Ok::<(), Box<dyn std::error::Error>>(())
```

`approximate_surface` chooses the knots too. It adds them one at a time, in the
direction where one more knot helps more, until the surface is within a
`FitTolerance` of every point. Each direction has its own limit on knots.

```rust
use fit::{FitTolerance, Parameterization, SurfaceLimits, approximate_surface, grid_parameters};
use geometry::Point3;

// A roof of nine by four points, with its ridge at x = 1/2.
let mut points = Vec::new();
for i in 0..9 {
    for j in 0..4 {
        let x = f64::from(i) / 8.0;
        points.push(Point3::new(x, f64::from(j), 0.5 - (x - 0.5).abs()));
    }
}
let t = grid_parameters(&points, 9, 4, Parameterization::default())?;
let limits = SurfaceLimits {
    tolerance: FitTolerance::new(1e-9)?,
    max_u_interior_knots: 5,
    max_v_interior_knots: 5,
};
let fit = approximate_surface(1, 1, &t.u, &t.v, &points, limits)?;
assert!(fit.max_residual <= 1e-9);
// One knot across the ridge, and none along it.
assert_eq!(fit.surface.u_knots().control_point_count(), 3);
assert_eq!(fit.surface.v_knots().control_point_count(), 2);
# Ok::<(), Box<dyn std::error::Error>>(())
```

The residual is measured at the points only. If the tolerance cannot be met, the
error is `FitError::SurfaceToleranceNotMet`, with the reason, the largest
distance that was left and the knots in each direction.

## Extruding a curve

`extrude_line`, `extrude_circle` and `extrude_spline` take the profile, a
`direction` (its own length is ignored), a `length` in millimetres and the
tolerance. Each gives an `Extrusion`: the surface, the `ParameterMap`, and a
`deviation`. The kind of surface follows the profile's type: a line gives a
`Plane`, a circle pushed along its own axis a `Cylinder`, and anything else a
`NurbsSurface` with `S(u, v) = C(u) + v e`, degree 1 in `v`. A spline that is
straight or circular stays a spline.

A line gives a `Plane` whose origin is the line's, whose `x` axis is the
line's direction and whose normal is the line's direction crossed with the
push.

A push that is not perpendicular sweeps a parallelogram, which a plane's
rectangle cannot hold, so the plane's `u` domain is widened to cover it and the
map has a shear. A point of the profile at `t`, pushed `s` along the direction,
is the plane's point at `map.apply(t, s)`, which is `(t + shear * s, scale * s)`.
`scale` is the perpendicular share of the direction, so the plane's `v` is not
the distance pushed unless the push is perpendicular.

A circle whose axis is within the angular tolerance of the direction, either
way, gives a `Cylinder` with the circle's own frame, radius and domain. Its `v`
runs from 0 to `scale * length`, so it is below 0 when the push is against the
axis, and `deviation` is the most a point can be sideways of the true
extrusion because the direction was taken as the axis. Any other direction
gives a spline surface from `NurbsCurve::from_circle`, whose `u` is the
spline's parameter, not the angle (see `AngleMap`), and whose map is
`shear` 0 and `scale` 1.

A direction along or against a line, within the angular tolerance of a
circle's plane, or along a spline's control points seen along the direction,
gives `ConstructError::DirectionInProfilePlane`: the surface would have no
area. A straight spline pushed across the direction is a strip, not an error.
A bad direction is refused first, then a bad length, then this. A spline
surface is refused for a length over `nurbs::MAX_KNOT`, 2^20 mm.

```rust
use construct::{ExtrudedSurface, extrude_circle, extrude_line};
use geometry::{Circle, Frame, Line, ParameterRange, Point3, Surface, Vector3};
use numeric::Tolerance;

let tolerance = Tolerance::default();
let line = Line::between(Point3::new(0.0, 0.0, 0.0), Point3::new(4.0, 0.0, 0.0), tolerance)?;

// Push up the y axis, 3 mm: a 4 by 3 rectangle in the xy plane.
let up = extrude_line(&line, Vector3::new(0.0, 1.0, 0.0), 3.0, tolerance)?;
assert_eq!(up.map.apply(4.0, 3.0), (4.0, 3.0));

// Push 3 mm along (0.6, 0.8, 0): the same plane, `u` widened to [0, 5.8].
let slanted = extrude_line(&line, Vector3::new(0.6, 0.8, 0.0), 3.0, tolerance)?;
let (u, v) = slanted.map.apply(4.0, 3.0);
let corner = slanted.surface.as_surface().evaluate(u, v)?;
assert!((corner - Point3::new(5.8, 2.4, 0.0)).length() < 1e-12);

// A circle pushed along its own axis is a cylinder, and `v` is the distance.
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    tolerance,
)?;
let circle = Circle::new(frame, 2.0, ParameterRange::new(0.0, 1.5)?, tolerance)?;
let tube = extrude_circle(&circle, Vector3::new(0.0, 0.0, 1.0), 4.0, tolerance)?;
assert!(matches!(tube.surface, ExtrudedSurface::Cylinder(_)));
assert_eq!(tube.map.apply(1.5, 4.0), (1.5, 4.0));

// Tilted, the same circle gives a spline surface.
let tilted = extrude_circle(&circle, Vector3::new(0.0, 0.6, 0.8), 4.0, tolerance)?;
assert!(matches!(tilted.surface, ExtrudedSurface::Spline(_)));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Building a body

A body changes only through its Euler operators. Each one checks its input
and either succeeds or leaves the body as it was. The operators are:

| Operator | Method | Does |
|---|---|---|
| MVFS / KVFS | `make_vertex_face_shell` / `kill_vertex_face_shell` | Starts or removes a shell of one face bounded by one vertex. |
| MEV / KEV | `make_edge_vertex` / `kill_edge_vertex` | Adds or removes an edge to a new vertex. |
| MEF / KEF | `make_edge_face` / `kill_edge_face` | Splits a face in two with a new edge, or joins two. |
| KEMH / MEKH | `kill_edge_make_hole` / `make_edge_kill_hole` | Turns a bridge edge into a hole in a face, or joins a hole to the face's outer loop. |
| — | `remove_face` / `cap_boundary` | Takes a face away and leaves its loop as a boundary of free halfedges, or puts a face on such a boundary. See [Opening and closing a boundary](#opening-and-closing-a-boundary). |
| — | `remove_faces` | Takes a set of faces away, with the edges and vertices only they used. A shell that falls apart becomes one shell per part. No operator joins them again. |

A `Corner` says where in a loop a new edge goes: `Corner::LoneVertex(loop)`
for a loop with no edges yet, or `Corner::Before(halfedge)` for the start of
that halfedge.

Every edge needs its curve and the p-curve of each halfedge on the surface of
the face it bounds. `EdgeGeometry` carries them. The p-curve has the same
parameter as the curve, so on a plane a line's p-curve is a `Line2` with unit
velocity over the same domain.

This builds a square sheet: one square face on each side of the plane, sharing
four edges.

```rust
use geometry::{Frame, Line, Line2, Plane, Point2, Point3, Vector2, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use topology::{Body, Corner, EdgeGeometry, IdSource};

let t = Tolerance::default();
// The plane z = 0, with u along x and v along y.
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    t,
)?;
let side = geometry::ParameterRange::new(-10.0, 10.0)?;
let plane = Arc::new(Plane::new(frame, side, side, t)?);

// The line from `a` to `b`, with the same p-curve for both halfedges, since
// both are on this plane.
let edge = |a: Point3, b: Point3| -> Result<EdgeGeometry, geometry::GeometryError> {
    let line = Line::between(a, b, t)?;
    let length = (b - a).length();
    let direction = Vector2::new((b.x - a.x) / length, (b.y - a.y) / length);
    let pcurve = Arc::new(Line2::new(
        Point2::new(a.x, a.y),
        direction,
        geometry::ParameterRange::new(0.0, length)?,
    )?);
    Ok(EdgeGeometry {
        curve: Arc::new(line),
        along: pcurve.clone(),
        against: pcurve,
    })
};

let corners = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(0.0, 1.0, 0.0),
];
let mut body = Body::new(IdSource::new());

// MVFS: one face, bounded by the vertex at the first corner.
let outer = body.make_vertex_face_shell(corners[0], plane)?;

// MEV three times: a path along three sides. Each call returns the halfedge
// to the new vertex; the next edge starts at the corner before its twin.
let first = body.make_edge_vertex(
    Corner::LoneVertex(outer),
    corners[1],
    edge(corners[0], corners[1])?,
)?;
let mut last = first;
for i in 1..3 {
    let twin = body.halfedges().get(last)?.twin();
    last = body.make_edge_vertex(Corner::Before(twin), corners[i + 1], edge(corners[i], corners[i + 1])?)?;
}

// MEF: close the square from the last corner back to the first. With no
// `FaceGeometry`, the new face is on the same plane.
let twin = body.halfedges().get(last)?.twin();
let front = body.make_edge_face(
    Corner::Before(twin),
    Corner::Before(first),
    edge(corners[3], corners[0])?,
    None,
)?;

// The new face winds anticlockwise about the plane's normal, so it faces up.
// The other is the back: it winds the other way, so its normal points into
// the solid, which is what a sense of `false` says.
let back = body.halfedges().get(body.halfedges().get(front)?.twin())?.parent_loop();
let back = body.loops().get(back.ok_or("no face on that side")?)?.face();
body.set_face_sense(back, false)?;

assert_eq!(body.vertices().len(), 4);
assert_eq!(body.edges().len(), 4);
assert_eq!(body.faces().len(), 2);
assert!(body.validate(t).is_ok());
# Ok::<(), Box<dyn std::error::Error>>(())
```

[`crates/topology/tests/box.rs`](../crates/topology/tests/box.rs) builds a
box this way, and
[`crates/topology/tests/cylinder.rs`](../crates/topology/tests/cylinder.rs) a
cylinder with a seam.

### Opening and closing a boundary

`remove_face` takes a face away and leaves its outer loop as a cycle of free
halfedges, in the same order: a boundary. It returns the halfedge that the loop
named, and needs no IDs. `cap_boundary` is its inverse: it puts a new face on
the cycle that a free halfedge is in, taking the face's surface and one p-curve
for each halfedge of the cycle, in order from that halfedge along `next`.
`remove_faces` takes a set of faces, with those of their edges and vertices
that nothing left uses. It can remove a face with holes, a face with a seam,
or every face of a shell. A shell that falls apart becomes one shell for each
part: the part with the shell's first remaining face keeps the shell, and the
others get new shells, one ID each.

The open body passes `validate_structure()`. Once it is a sheet (`set_kind`, see
[Body kind](#body-kind)) it passes `validate()` too if its geometry is right; as
a solid, `validate()` reports a free edge. Nothing checks geometry in the
operators: the new face's surface and p-curves are the caller's. The new face's
sense is `true`, as MVFS gives; `set_face_sense` changes it.

A face is refused, with the body as it was, if it has a hole
(`FaceHasOtherLoops`), is a lone vertex (`LoopHasNoEdges`), is the only face of
its shell (`OnlyFaceOfShell`), has an edge whose other side is free or on the
same face, which would be left as a wire (`EdgeWouldBeWire`), or would leave two
free halfedges at one vertex (`PinchedBoundary`). `remove_faces` is the way
round the first four; of these five, it refuses only the last.

```rust
use geometry::{Frame, Line, Line2, Plane, Point2, Point3, Vector2, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use topology::{Body, Corner, EdgeGeometry, FaceGeometry, IdSource};

let t = Tolerance::default();
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    t,
)?;
let side = geometry::ParameterRange::new(-10.0, 10.0)?;
let plane = Arc::new(Plane::new(frame, side, side, t)?);

// The line from `a` to `b` in the plane, as a p-curve.
let line2 = |a: Point3, b: Point3| -> Result<Line2, geometry::GeometryError> {
    let length = (b - a).length();
    Line2::new(
        Point2::new(a.x, a.y),
        Vector2::new((b.x - a.x) / length, (b.y - a.y) / length),
        geometry::ParameterRange::new(0.0, length)?,
    )
};
let edge = |a: Point3, b: Point3| -> Result<EdgeGeometry, geometry::GeometryError> {
    let pcurve = Arc::new(line2(a, b)?);
    Ok(EdgeGeometry {
        curve: Arc::new(Line::between(a, b, t)?),
        along: pcurve.clone(),
        against: pcurve,
    })
};

// The square sheet of "Building a body": two faces, four edges.
let corners = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(0.0, 1.0, 0.0),
];
let mut body = Body::new(IdSource::new());
let outer = body.make_vertex_face_shell(corners[0], plane.clone())?;
let first = body.make_edge_vertex(Corner::LoneVertex(outer), corners[1], edge(corners[0], corners[1])?)?;
let mut last = first;
for i in 1..3 {
    let twin = body.halfedges().get(last)?.twin();
    last = body.make_edge_vertex(Corner::Before(twin), corners[i + 1], edge(corners[i], corners[i + 1])?)?;
}
let twin = body.halfedges().get(last)?.twin();
let front = body.make_edge_face(Corner::Before(twin), Corner::Before(first), edge(corners[3], corners[0])?, None)?;
let back = body.halfedges().get(body.halfedges().get(front)?.twin())?.parent_loop();
let back = body.loops().get(back.ok_or("no face on that side")?)?.face();

// Take the back away: one face, one boundary of four free halfedges.
let boundary = body.remove_face(back)?;
assert_eq!(body.faces().len(), 1);
assert!(body.halfedges().get(boundary)?.parent_loop().is_none());
assert!(body.validate_structure(t).is_ok());

// Put a face back. One p-curve for each free halfedge, from `boundary` on.
let mut pcurves: Vec<Arc<dyn geometry::Curve2 + Send + Sync>> = Vec::new();
let mut at = boundary;
loop {
    let h = body.halfedges().get(at)?;
    let from = body.vertices().get(h.origin())?.position();
    let to = body.vertices().get(body.halfedges().get(h.next())?.origin())?.position();
    pcurves.push(Arc::new(line2(from, to)?));
    at = h.next();
    if at == boundary {
        break;
    }
}
let cap = body.cap_boundary(boundary, FaceGeometry { surface: plane, pcurves })?;
body.set_face_sense(cap, false)?;
assert_eq!(body.faces().len(), 2);
assert!(body.validate(t).is_ok());

// A shell with one face left cannot lose it: the front is refused, and the
// body stays as it was.
let _ = body.remove_face(cap)?;
let front_loop = body.halfedges().get(front)?.parent_loop().ok_or("free")?;
let front_face = body.loops().get(front_loop)?.face();
assert_eq!(
    body.remove_face(front_face),
    Err(topology::TopologyError::OnlyFaceOfShell)
);
assert_eq!(body.faces().len(), 1);
# Ok::<(), Box<dyn std::error::Error>>(())
```

[`crates/topology/tests/remove_face.rs`](../crates/topology/tests/remove_face.rs),
[`cap_boundary.rs`](../crates/topology/tests/cap_boundary.rs) and
[`remove_faces.rs`](../crates/topology/tests/remove_faces.rs) show each
refusal, the round trip on a box, a cylinder and a long loop, and the shells
that fall apart.

## Reading a body

Entities refer to each other by `Handle`, which is valid only within the body
that made it. `body.vertices()`, `halfedges()`, `edges()`, `loops()`,
`faces()` and `shells()` look them up, and each entity's methods follow the
links: a halfedge's `twin()`, `next()`, `prev()`, `origin()`, `edge()` and
`parent_loop()`; a loop's `face()` and `boundary()`; a face's `outer_loop()`,
`inner_loops()` and `surface()`. A halfedge's `parent_loop()` and `pcurve()` are
`None` if there is no face on its side of the edge: a free halfedge, on an
open boundary. `remove_face` and `remove_faces` make them (see "Opening and
closing a boundary"). The Euler operators refuse one with
`TopologyError::FreeHalfEdge`, and `Body::record` saves it with no loop and no
p-curve.

For anything that must outlive a rebuild, use the `StableId` from
`body.vertices().id(handle)` and the like. IDs come from an `IdSource`, and a
body never gives one out twice.

## Checking a body

`validate(tolerance)` is for a finished body. It checks that the links agree,
that the counts satisfy the Euler-Poincaré formula, that each shell is
connected, that every position is finite, that no stored tolerance is above the
growth limit (see [Growth limit](#growth-limit)), and that vertex coincidence
is transitive (see [Coincidence](#coincidence)). It also checks that each loop
winds the right way in its face's (u, v) space: an outer loop anticlockwise
about the outward normal, and a hole clockwise. The winding is decided exactly,
from the p-curves' (u, v) positions. A loop that encloses no
area, such as a face with a spur, fails with `Fault::DegenerateLoop`. A loop
with any p-curve other than a `Line2`, `Circle2` or `Ellipse2`, a loop of
several edges where one is a `Circle2` or `Ellipse2`, and a loop with no edges are
skipped, not failed. A loop of one `Ellipse2` edge is judged, by the way it turns. It does not check
that edges lie on their faces' surfaces.

Which way is outward is the face's sense. `Face::same_sense()` is `true` if
the surface normal points out of the solid and `false` if it points in. Faces
start with `true`, a face made by splitting another takes the sense of the one
it split, and `Body::set_face_sense(face, sense)` changes it. Setting the
sense does not rewind the loops; `validate()` reports a face whose loops and
sense disagree, with `Fault::WrongLoopWinding`.

A body that is part-built has no winding to check yet: a face with a spur has
no area. Check it with `validate_structure(tolerance)`, which is `validate`
without the winding check. `Body::from_record` uses it too, so that a record
saved before faces had a sense still loads. Call `validate` on a loaded body
that should be finished.

Both accept free halfedges that keep these rules: a free halfedge is in a
closed cycle of free halfedges (`Fault::BoundaryNotClosed`), its twin is on a
face (`Fault::WireEdge`), and at most one free halfedge starts at a vertex
(`Fault::PinchedBoundary`). Each cycle counts as one more face in the
Euler-Poincaré formula, `V - E + F + B - (L - F) - 2(S - G) = 0`, in the shell
of the face beside it. Nothing checks where a free halfedge lies.

## Body kind

A body is a solid or a sheet. `BodyKind::Solid` encloses a volume;
`BodyKind::Sheet` is a surface with no inside, with or without a boundary.
`Body::new` makes a solid, `body.kind()` reads the kind, and
`body.set_kind(kind)` changes it. `set_kind` checks nothing and cannot fail, so
a solid can be built face by face with its kind set first. No operator reads or
changes the kind. The kind is stated and the free halfedges are computed;
neither is worked out from the other.

`validate()` fails with `Fault::FreeEdgeOnSolid` on a solid with a free
halfedge. It names the edge of the first free halfedge in storage order, and
reports it before any winding fault. A sheet may have free halfedges or none.
`validate_structure()` never reads the kind. For a sheet, `Face::same_sense()`
says whether the surface normal points toward the front.

A record keeps the kind, and `from_record` loads it without checking it against
the free halfedges, so an open solid loads. In JSON a solid has no `"kind"` key,
and a record without one is a solid; a sheet has `"kind":"Sheet"`. Any other
value is a `serde` error.

```rust
use geometry::{Frame, Line, Line2, Plane, Point2, Point3, Vector2, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use topology::{Body, BodyKind, Corner, EdgeGeometry, Entity, Fault, IdSource};

let t = Tolerance::default();
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    t,
)?;
let side = geometry::ParameterRange::new(-10.0, 10.0)?;
let plane = Arc::new(Plane::new(frame, side, side, t)?);
let edge = |a: Point3, b: Point3| -> Result<EdgeGeometry, geometry::GeometryError> {
    let length = (b - a).length();
    let pcurve = Arc::new(Line2::new(
        Point2::new(a.x, a.y),
        Vector2::new((b.x - a.x) / length, (b.y - a.y) / length),
        geometry::ParameterRange::new(0.0, length)?,
    )?);
    Ok(EdgeGeometry {
        curve: Arc::new(Line::between(a, b, t)?),
        along: pcurve.clone(),
        against: pcurve,
    })
};

// The square sheet of "Building a body": two faces, four edges.
let corners = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(0.0, 1.0, 0.0),
];
let mut body = Body::new(IdSource::new());
assert_eq!(body.kind(), BodyKind::Solid);
let outer = body.make_vertex_face_shell(corners[0], plane)?;
let first = body.make_edge_vertex(Corner::LoneVertex(outer), corners[1], edge(corners[0], corners[1])?)?;
let mut last = first;
for i in 1..3 {
    let twin = body.halfedges().get(last)?.twin();
    last = body.make_edge_vertex(Corner::Before(twin), corners[i + 1], edge(corners[i], corners[i + 1])?)?;
}
let twin = body.halfedges().get(last)?.twin();
let front = body.make_edge_face(Corner::Before(twin), Corner::Before(first), edge(corners[3], corners[0])?, None)?;
let back = body.halfedges().get(body.halfedges().get(front)?.twin())?.parent_loop();
let back = body.loops().get(back.ok_or("no face on that side")?)?.face();
body.set_face_sense(back, false)?;

// Closed, so it is valid as either kind.
assert!(body.validate(t).is_ok());
body.set_kind(BodyKind::Sheet);
assert!(body.validate(t).is_ok());

// Open it. As a sheet that is fine; as a solid it is a fault, on an edge of
// the boundary.
body.remove_face(back)?;
assert!(body.validate(t).is_ok());
body.set_kind(BodyKind::Solid);
assert!(body.validate_structure(t).is_ok());
let fault = body.validate(t).unwrap_err();
assert_eq!(fault.fault, Fault::FreeEdgeOnSolid);
assert!(matches!(fault.entity, Entity::Edge(_)));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Entity tolerance

A vertex or an edge can carry a linear tolerance of its own, in millimetres, for
a place where the geometry is looser than the session's. `vertex.tolerance()`
and `edge.tolerance()` give it as an `Option<f64>`: `None`, which every new
entity has, means the session's tolerance applies. `body.set_vertex_tolerance`
and `body.set_edge_tolerance` store a value or clear it with `None`. They
refuse, leaving the body as it was, a stale handle with
`TopologyError::StaleHandle`, and, checked second, a value that is not positive
and finite with `TopologyError::InvalidTolerance`. Zero, `-0.0`, a negative
number, NaN and infinity are refused; `5e-324` and `f64::MAX` are not. A value
is stored as given, even one below the session's: the body does not know the
session's tolerance, and a smaller value has no effect once it is combined with
it. An entity's value is its own: setting an edge's does not set its vertices',
and no operator changes a value it keeps. KEV, the inverse of MEV, removes the
end vertex with its value.

`Tolerance::with_linear_at_least(value)` combines the two: it returns the
tolerance with its linear value raised to `value` if that is larger, and the
tolerance itself, bit for bit, if `value` is equal or smaller. The angular value
is kept. It refuses a `value` that is not positive and finite, even one below
the tolerance, with `ToleranceError::NotPositiveFinite`. The result's linear
value is one of the two, so the order of several calls does not matter.

### Growth limit

A stored value may be at most `Tolerance::GROWTH_LIMIT` (10) times the session's
linear tolerance, which is `tolerance.max_entity_linear()`: the product rounded
to nearest in `f64`, and `+inf` if it overflows. A value `<=` the limit passes,
one equal to it too; above it, `validate()` and `validate_structure()` fail
with `Fault::ToleranceTooLoose` at the vertex or the edge. Every vertex is
checked in storage order, then every edge, and the first one that fails is
named. The check comes after the positions are known to be finite and before
coincidence, so a looser value never reaches the coincidence check.

The setters have no upper limit, because the body does not know the session's
tolerance. So loosening an entity can make a valid body invalid: validate it
again. Because the limit is the rounded `f64` product, with a session value of
`1e-6` it is `9.999999999999999e-6`, one step under the decimal `1e-5`, which is
therefore above it. With `1e-5` the limit is exactly the literal `1e-4`.

`validate()` compares vertices at the larger of their two effective tolerances
(see [Coincidence](#coincidence)): the session's, widened to the stored value
if that is larger. No operator splits an edge or merges two entities.
One that does must copy the value of a split edge to both pieces, and keep the
larger value of a merge.

A record keeps the values. In JSON a vertex or an edge writes `"tolerance"` as
its last key, and leaves it out when `None`; a record without the key has
`None`. `from_record` refuses a value that is not positive and finite with
`LoadError::InvalidTolerance`, carrying the ID of the vertex or edge. It checks
before it builds the edge's curve, so a bad value with a bad curve reports the
value. A value above the growth limit of the tolerance passed to `from_record`
is refused later, by the validation that ends the load, as `LoadError::Invalid`
with `Fault::ToleranceTooLoose`. `VertexRecord` and `EdgeRecord` have the new
field `tolerance`, so a struct literal needs it.

```rust
use geometry::{Frame, Line, Line2, ParameterRange, Plane, Point2, Point3, Vector2, Vector3};
use numeric::{Tolerance, ToleranceError};
use std::sync::Arc;
use topology::{Body, Corner, EdgeGeometry, IdSource, TopologyError};

let t = Tolerance::default();
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    t,
)?;
let side = ParameterRange::new(-10.0, 10.0)?;
let plane = Arc::new(Plane::new(frame, side, side, t)?);
let pcurve = Arc::new(Line2::new(
    Point2::new(0.0, 0.0),
    Vector2::new(1.0, 0.0),
    ParameterRange::new(0.0, 1.0)?,
)?);
let edge = EdgeGeometry {
    curve: Arc::new(Line::between(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), t)?),
    along: pcurve.clone(),
    against: pcurve,
};

// One edge and its two vertices.
let mut body = Body::new(IdSource::new());
let start = body.make_vertex_face_shell(Point3::new(0.0, 0.0, 0.0), plane)?;
let halfedge = body.make_edge_vertex(Corner::LoneVertex(start), Point3::new(1.0, 0.0, 0.0), edge)?;
let halfedge = body.halfedges().get(halfedge)?;
let (vertex, edge) = (halfedge.origin(), halfedge.edge());

// A new entity has none. A stored value is read back as it was set.
assert_eq!(body.vertices().get(vertex)?.tolerance(), None);
body.set_vertex_tolerance(vertex, Some(1e-4))?;
assert_eq!(body.vertices().get(vertex)?.tolerance(), Some(1e-4));
assert_eq!(body.edges().get(edge)?.tolerance(), None);

// Zero is refused, and the stored value stays.
assert_eq!(body.set_vertex_tolerance(vertex, Some(0.0)), Err(TopologyError::InvalidTolerance));
assert_eq!(body.vertices().get(vertex)?.tolerance(), Some(1e-4));
body.set_vertex_tolerance(vertex, None)?;
assert_eq!(body.vertices().get(vertex)?.tolerance(), None);

// The session's tolerance, widened to the stored value.
let wider = Tolerance::default().with_linear_at_least(1e-4)?;
assert_eq!(wider.linear(), 1e-4);
assert_eq!(wider.angular(), Tolerance::default().angular());
assert_eq!(Tolerance::default().with_linear_at_least(1e-6)?, Tolerance::default());
assert_eq!(
    Tolerance::default().with_linear_at_least(-1.0),
    Err(ToleranceError::NotPositiveFinite),
);

// The growth limit: 10 times the session's, here exactly 1e-4.
assert_eq!(Tolerance::GROWTH_LIMIT, 10.0);
assert_eq!(Tolerance::default().max_entity_linear(), 1e-4);
# Ok::<(), Box<dyn std::error::Error>>(())
```

A box with one vertex at the limit, then one step above it:

```rust
use numeric::Tolerance;
use test_bodies::{block, world};
use topology::{Entity, Fault};

let t = Tolerance::default();
let mut body = block([2.0, 3.0, 5.0], &world(), t)?.body;
let vertex = body.vertices().iter().map(|(h, _)| h).next().ok_or("no vertex")?;

// At the limit it passes.
body.set_vertex_tolerance(vertex, Some(t.max_entity_linear()))?;
assert!(body.validate(t).is_ok());

// One step above is refused, at that vertex. The setter did not mind.
body.set_vertex_tolerance(vertex, Some(t.max_entity_linear().next_up()))?;
let error = body.validate(t).unwrap_err();
assert_eq!(error.fault, Fault::ToleranceTooLoose);
assert_eq!(error.entity, Entity::Vertex(vertex));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Saving and loading

`body.record()` gives a `BodyRecord`: plain data, sorted by ID, with each
curve and surface as a record from the `records` crate. `Body::from_record(&record, ids,
tolerance)` rebuilds the body with the same IDs and checks its structure with
`validate_structure`, not its winding.

```rust
use topology::{Body, IdSource};
use numeric::Tolerance;

let body = Body::new(IdSource::new());
let record = body.record()?;
let loaded = Body::from_record(&record, IdSource::new(), Tolerance::default())?;
assert_eq!(loaded.record()?, record);
# Ok::<(), Box<dyn std::error::Error>>(())
```

A free halfedge has no loop and no p-curve in its record. A halfedge record
with one and not the other fails to load with `LoadError::LoopWithoutPcurve` or
`LoadError::PcurveWithoutLoop`.

With the `serde` feature, records serialize with serde. JSON is meant for
debugging and tests. Enable `serde_json`'s `float_roundtrip` feature, or
coordinates can come back one bit off. A free halfedge's loop and p-curve are
left out of JSON, so the JSON of a halfedge on a face is as before.

A record keeps what each shape's constructor takes, and loading goes back
through the constructor. Lines and frames normalize their directions there,
so one that is not along an axis can come back with its last bit changed,
and again on each reload. Compare such geometry within tolerance.

Only `Line`, `Circle`, `Plane`, `Cylinder`, `Line2`, `Circle2`, `NurbsCurve`,
`NurbsCurve2` and `NurbsSurface` have records: `records` recognises a shape by downcasting it
through `as_any()`, and a shape it does not know has none. A body that uses
another `Curve`, `Curve2` or `Surface` cannot be saved, and `record()` fails
with `TopologyError::NoGeometryRecord`.

A spline comes back bit for bit: its degree, knots, points and weights are
stored as given and rebuilt by the same constructor. `build` fails with a
`RecordError`, which wraps the `NurbsError` of a bad spline or the
`GeometryError` of a bad analytic shape.

```rust
use geometry::Point3;
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsCurve};
use records::{CurveRecord, RecordError};

let knots = KnotVector::new(1, vec![0.0, 0.0, 2.0, 2.0])?;
let curve = NurbsCurve::new(
    knots,
    vec![Point3::new(0.0, 0.0, 0.0), Point3::new(2.0, 0.0, 0.0)],
    vec![1.0, 0.5],
)?;
let record = CurveRecord::of(&curve).expect("a NurbsCurve has a record");
let rebuilt = record.build(Tolerance::default())?;
let rebuilt = rebuilt.as_any().downcast_ref::<NurbsCurve>().unwrap();
assert_eq!(rebuilt.weights(), curve.weights());

// A weight of zero is refused when the record is built.
let CurveRecord::NurbsCurve { knots, control_points, .. } = record else { unreachable!() };
let bad = CurveRecord::NurbsCurve { knots, control_points, weights: vec![1.0, 0.0] };
assert!(matches!(bad.build(Tolerance::default()), Err(RecordError::Nurbs(_))));
# Ok::<(), Box<dyn std::error::Error>>(())
```

A surface is saved the same way. Its record holds the knots in `u` and in `v`,
and the points and weights in the order `NurbsSurface::new` takes, with `v`
fastest.

```rust
use geometry::Point3;
use numeric::Tolerance;
use nurbs::{KnotVector, NurbsSurface};
use records::SurfaceRecord;

let surface = NurbsSurface::new(
    KnotVector::new(1, vec![0.0, 0.0, 3.0, 3.0])?,
    KnotVector::new(1, vec![0.0, 0.0, 2.0, 2.0])?,
    vec![
        Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 2.0, 0.0),
        Point3::new(3.0, 0.0, 0.0), Point3::new(3.0, 2.0, 1.0),
    ],
    vec![1.0, 1.0, 1.0, 0.5],
)?;
let record = SurfaceRecord::of(&surface).expect("a NurbsSurface has a record");
let rebuilt = record.build(Tolerance::default())?;
let rebuilt = rebuilt.as_any().downcast_ref::<NurbsSurface>().unwrap();
assert_eq!(rebuilt, &surface);
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Writing STEP

The `step` crate writes ISO 10303-21 (Part 21) files. `Part21Writer` takes a
`Header` and adds instances one at a time with `add(keyword, &[Value])`, which
returns the instance's `InstanceId` to use as a `Value::Reference` later. Every
value is checked as it goes in, so building a file can fail and
`Part21Writer::finish()` cannot. References may only point to instances already
added.

`write_ap242_header_and_context` starts an AP242 file: the header, a product
described by a `ProductSpec`, and millimetre, radian and steradian units with
a 3D representation context whose uncertainty is the length you pass in
(`context_uncertainty` takes the largest of a set of tolerances). It returns
the writer and the `ContextIds` that shapes will refer to; the doctest in the
crate's `//!` docs shows a complete call.

`export_body(&body, &options)` writes a whole body as an AP242 file. The body
must have exactly one shell, and every edge and face must be a line, circle,
plane or cylinder. `ExportOptions` carries the product,
the time stamp and the uncertainty, so the same body always gives the same
file. It is built with `ExportOptions::new(product, time_stamp)`, which leaves
the description and file name empty and takes the kernel's 1e-5 mm as the
uncertainty, and changed with `with_description`, `with_file_name` and
`with_length_uncertainty_mm`. The uncertainty is written as given, and must
be at least the largest tolerance stored on any vertex or edge of the body: a
smaller one is refused with `ExportError::UncertaintyBelowTolerance`, which
names both, after a value that is not positive and finite
(`InvalidUncertainty`). A body with nothing stored is written as it always
was. The file has one uncertainty, not one per entity, so the detail is lost:
a file read back is as loose as the import measures each entity, and a stored
value that was only a claim, with no gap behind it, does not come back. The
options and results of the `step` crate
(`ImportOptions`, `ExportOptions`, `ImportedBody`, `IdOrigin`,
`ToleranceOrigin`, `ExportError`)
are non-exhaustive, so a later field or variant does not break a caller: they
cannot be written as struct literals, and a `match` needs a `_` arm. A shell whose faces all lie on one plane or one cylinder, such as the
two-sided sheet, is written as an `OPEN_SHELL` in a surface model; any other
shell as a `CLOSED_SHELL` in a `MANIFOLD_SOLID_BREP`. Each entity made from a
kernel entity is named `rcad:<n>` after its stable ID.

A face with holes is written with one `FACE_OUTER_BOUND` and a `FACE_BOUND`
for each hole, on a plane or a cylinder alike. `export_body` does not validate
the body, so call `validate()` first. A body with no shell or with several, or
a shape export cannot write, such as an ellipse, a cone, or a NURBS curve or surface, fails with an `ExportError`
before any text is returned: `Unsupported` names the type and the edge or face.
A NURBS p-curve is not written, so it does not stop the export.

## Reading STEP

`step::read(&bytes)` reads any Part 21 file into a `Part21File` of untyped
instances. `import_body(&file, &options, ids)` builds the body in it, from the
entities `export_body` writes, and fails with an `ImportError` naming the
keyword and instance number of the first entity it cannot use.

What it accepts, today:

- one `MANIFOLD_SOLID_BREP` on a `CLOSED_SHELL`, or one
  `SHELL_BASED_SURFACE_MODEL` on one `OPEN_SHELL` or `CLOSED_SHELL`;
- `ADVANCED_FACE`s on a `PLANE` or a `CYLINDRICAL_SURFACE`, with a
  `FACE_OUTER_BOUND` and any number of `FACE_BOUND`s, each an `EDGE_LOOP` or
  `VERTEX_LOOP`. A face with one bound may give it as a `FACE_BOUND`;
- `EDGE_CURVE`s on a `LINE` or a `CIRCLE`, each used once in each direction. So
  an open shell with a boundary edge is refused for now (task B5 in
  [plan.md](plan.md));
- lengths in millimetres.

Anything else that the body uses, such as B-spline curves and surfaces, cones or
spheres, fails with an `ImportError`. So does a file with several bodies or with
another kind of body, such as a `BREP_WITH_VOIDS`. Entities that the body doesn't
refer to, such as colours, are ignored. Nothing is repaired.

A cylinder's side can have holes. On a full-turn face the outer loop covers one
turn of `u`, and a hole's p-curves are moved by whole turns until the hole is
inside it, so a window cut in a cylinder's side comes through as an inner
loop, and the piece cut out as a face of its own. The tests cover windows
anywhere but across the seam, at any angle and from any starting edge of
either loop, and a round trip through `export_body`; see
[`crates/step/tests/import_holes.rs`](../crates/step/tests/import_holes.rs).

The body is built and checked at `options.tolerance`, by default
`IMPORT_LINEAR_TOLERANCE_MM` (1e-4 mm), ten times looser than the kernel's;
`ImportOptions::default().with_tolerance(t)` sets another.
A vertex or a curve off its curve or surface by strictly less is accepted as
it is; at the tolerance or more it is an error. The result carries the
tolerance, to pass to `validate()` later: the tolerance the body was imported
at and must be worked on at. The growth limit is ten times it, so a body
imported at the default has room for a stored value up to 1e-3 mm. P-curves
and surface domains are worked out, since the file has none. Stable IDs are
read back from the `rcad:<n>` names when every entity has one and `ids` has
given none of them out, and are fresh from `ids` otherwise;
`ImportedBody::ids` says which.

Each vertex and edge stores what the import measured on it, not the tolerance
of the whole body. A vertex stores the smallest `f64` at which it coincides,
exactly, with the point where each of its edges' curves is trimmed for it, and
an edge stores the next `f64` above the farthest its curve is from the surface
of a face it bounds, plus the arc its p-curve was moved round a cylinder to
meet its neighbours. A value of 1e-5 mm, the kernel's tolerance, or less is
not stored: the vertex or edge has `None`, so a body we wrote comes back as
tight as it left. A vertex's gaps are on the vertex alone, not on its edges.
Read them with `Vertex::tolerance` and `Edge::tolerance`.

A file states one length uncertainty, and the import does not read it unless
asked: with `ImportOptions::default().with_use_file_uncertainty(true)`, the
largest length uncertainty the file gives is read after its units and before
any gap. If it is at least `options.tolerance` (`u >= option`), the body is
imported at the next `f64` above it, so that an entity exactly that far off is
accepted, and `ImportedBody::tolerance_origin` is `ToleranceOrigin::File`;
otherwise the option is used and the origin is `ToleranceOrigin::Options`. A
value that is not a positive, finite length is `ImportError::Malformed`,
naming the instance. The flag is off by default, since a file can state any
number.

The `topology` crate this guide is tested from does not depend on `step`, so
this example is marked as text here and runs as a doctest of the `step`
crate, in its `//!` docs. `crates/step/tests/usage.rs` checks that the two
copies match.

```text
use step::{IdOrigin, ImportOptions, ToleranceOrigin, import_body, read};
use topology::IdSource;

let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/box.stp");
let file = read(&std::fs::read(path)?)?;
let imported = import_body(&file, &ImportOptions::default(), IdSource::new())?;
assert_eq!(imported.body.faces().len(), 6);
assert_eq!(imported.ids, IdOrigin::Restored);
assert_eq!(imported.tolerance.linear(), 1e-4);
assert!(imported.body.validate(imported.tolerance).is_ok());
// A file we wrote comes back with nothing stored on its vertices.
assert!(imported.body.vertices().iter().all(|(_, v)| v.tolerance().is_none()));
// The file's own uncertainty is read only when asked. The box states 1e-5,
// under the option's 1e-4, so the option's tolerance is kept.
let options = ImportOptions::default().with_use_file_uncertainty(true);
let again = import_body(&file, &options, IdSource::new())?;
assert_eq!(again.tolerance_origin, ToleranceOrigin::Options);
assert_eq!(again.tolerance, imported.tolerance);
```

## Examples

Two of the three runnable examples, in
[`crates/topology/examples/`](../crates/topology/examples), save and load
bodies as JSON. Both need the `serde` feature.

`make_bodies` builds a square sheet, a unit box and a cylinder with the Euler
operators, and writes each as pretty JSON into a directory:

```bash
cargo run -p topology --features serde --example make_bodies -- out
```

`modify` loads a body, splits its first four-sided planar face along a
diagonal with one MEF, validates, prints the counts before and after, and
writes the result:

```bash
cargo run -p topology --features serde --example modify -- crates/topology/examples/data/square_sheet.json out/split.json
```

`to_step`, in [`crates/step/examples/`](../crates/step/examples), writes the same
three bodies as STEP files. It needs no feature:

```bash
cargo run -p step --example to_step -- out
```

The JSON output is checked in under
[`crates/topology/examples/data/`](../crates/topology/examples/data), and
`crates/topology/tests/examples.rs` checks that the examples still write it
byte for byte.
