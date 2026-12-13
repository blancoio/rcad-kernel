# Curves and surfaces

The analytic shapes, the `Curve`, `Curve2` and `Surface` contracts, breaks and derivatives.

**Status: first draft.**

This chapter covers the `geometry` crate and the `shape-checks` crate that
tests it. NURBS shapes implement the same traits and are in
[NURBS](07-nurbs.md). A sphere, cone, torus and ellipse do not exist yet;
[design.md](../design.md#geometry-layer) says analytic shapes stay distinct
types beside NURBS rather than being converted to it.

## Lines, circles, planes, cylinders

Four model-space shapes implement the traits, and two parameter-space curves
implement `Curve2`. All are in `crates/geometry/src/`.

| Shape | File | Parameter | Domain rule |
|---|---|---|---|
| `Line` | `line.rs` | `u` is signed distance in mm along a unit direction | any `ParameterRange` at least the linear tolerance long |
| `Circle` (also arcs) | `circle.rs` | `u` is an angle in radians, anticlockwise about the frame's z axis | at most one turn, ends within `ParameterRange::MAX_ANGLE` |
| `Plane` | `plane.rs` | `u`, `v` are distances along the frame's x and y axes | each side at least the linear tolerance |
| `Cylinder` | `cylinder.rs` | `u` is an angle, `v` a distance along the axis | as `Circle` in `u`, as `Plane` in `v` |
| `Line2` (p-curve) | `line2.rs` | `p(t) = origin + t * velocity`; velocity is not normalized | no length check; no tolerance |
| `Circle2` (p-curve) | `circle2.rs` | `t` is an angle, with an explicit `Winding` | as `Circle` |

Choices that shape the code, each with its rejected alternative in the
decisions log:

- Parameters are always finite, so `Line` and `Plane` are bounded segments
  and rectangles, never infinite ([PR #3](../decisions.md#pr-3--2026-12-11)).
- A circle's parameter is an angle, not arc length, so that a full turn does
  not depend on the radius ([PR #4](../decisions.md#pr-4--2026-12-11)).
- There is no `Arc` type. An arc is a `Circle` whose domain is shorter than
  a full turn, so code that needs to know whether a circle is closed looks
  at its domain (PR #4).
- Seams are explicit. A full `Cylinder` has an ordinary closed `u` domain;
  parameters never wrap, and `u = start` and `u = end` are two parameter
  values for the same line in space, agreeing up to rounding. A face that
  goes all the way round therefore needs a seam edge, used once from each
  side with its own p-curve (PR #4, and the `# Seam` section of the
  `Cylinder` docs).
- A p-curve shares its edge curve's parameter, so `Line2` keeps its velocity
  as given and `Circle2` carries an explicit winding
  ([PR #11](../decisions.md#pr-11--2026-12-11)). This is how topology can
  hold one parameter per edge and still give each halfedge its own path on
  its own face ([04-topology.md](04-topology.md)).

Constructors check their input and return `GeometryError`
(`crates/geometry/src/error.rs`). Lengths in millimetres are checked against
the linear tolerance with `<`: `Tolerance::is_zero` is `|value| < linear`,
so a length exactly at the tolerance is accepted. Angles get no tolerance.
The full-turn check is `end > start + TAU`, not `length() > TAU`, because
rounding can make the length of a range built as `start + TAU` exceed `TAU`.
[PR #44](../decisions.md#pr-44--2026-12-12) records why a bound on the
angle's magnitude, rather than a tolerance, keeps that check accurate.
`Line::between` decides "the two points coincide" through
`Point3::coincides_with`, the same exact decision `validate()` uses
([PR #67](../decisions.md#pr-67--2026-12-12), and
[02-exact-predicates.md](02-exact-predicates.md)).

A result too large for an `f64` is `GeometryError::Overflow`, never a point
with infinite coordinates ([PR #41](../decisions.md#pr-41--2026-12-12)).

## Frames and parameter ranges

`Frame` (`frame.rs`) is a right-handed orthonormal system: an origin and
`x_axis`, `y_axis`, `z_axis`. `Frame::new` takes a z axis and an x *hint*.
The z axis is kept exactly (after normalizing); the x axis is the hint with
its z component removed, and `y = z x x`. Two details:

- the angle between the hint and the axis is measured with `atan2` of the
  cross and dot products, since `acos` of the dot cannot resolve angles as
  small as the angular tolerance;
- the hint is orthogonalized twice, because for a nearly parallel hint the
  first pass cancels most digits and leaves a residual along z.

A hint parallel or antiparallel within the angular tolerance is
`ParallelAxes`.

`ParameterRange` (`parameter_range.rs`) is a closed, finite, non-empty
interval with `start < end`. It is not normalized to `[0, 1]`: each shape
keeps its own natural parameter. `ParameterRange::check` is exact, with no
tolerance, because a length tolerance has no fixed meaning in parameter space
and a caller whose parameter drifted past an end by rounding must clamp it on
purpose (PR #3). `FULL_TURN` is `[0, 2π]`. `MAX_ANGLE` is 2^13 radians: at
that bound an angle is stored to under 1e-12 rad, so a point on a circle of
1 km radius moves by under 1e-6 mm.

`BoundingBox` (`bounding_box.rs`) is a finite axis-aligned box.
`Curve::bounding_box` need not be the tightest box and is not padded by a
tolerance. `Circle`'s box takes the arc's end points plus any axis-extreme
points the arc reaches, found from `atan2` of the frame's axis components. A
box that overflows reports `Overflow`
([PR #47](../decisions.md#pr-47--2026-12-12)).

## The shape contracts

Topology holds shapes as `Arc<dyn ... + Send + Sync>`
([PR #8](../decisions.md#pr-8--2026-12-11)), so each trait is usable as a
trait object and is the whole interface other crates see.

`Curve` (`curve.rs`), over `Point3`:

| Method | Meaning |
|---|---|
| `domain` | the parameter range |
| `evaluate(u)` | the point; fails out of domain (`ParameterOutOfDomain`) or on overflow |
| `derivatives(u, order)` | the point and derivatives `1..=order`, at least order 2; above `MAX_DERIVATIVE_ORDER` (16) is `UnsupportedDerivativeOrder` |
| `derivatives_from(u, order, side)` | the one-sided limit (next section) |
| `breaks` | parameters where a derivative may jump (next section) |
| `tangent`, `tangent_from` | the unit tangent, by the rule below |
| `bounding_box` | a box around the whole curve |
| `record` | what to save, or `None` for a shape this crate cannot rebuild |

`Curve2` (`curve2.rs`) is the same over `Point2`, without the box. `Surface`
(`surface.rs`) is over a rectangular domain, with `u_domain`, `v_domain`,
`evaluate`, `derivatives(u, v, order)`, `normal`, `derivatives_from` taking a
`Side` per parameter, `u_breaks`, `v_breaks`, `checked_normal`,
`bounding_box` and `record`.

Derivatives are held in the containers in `derivatives.rs`:
`CurveDerivatives`, `Curve2Derivatives` and `SurfaceDerivatives`.
`SurfaceDerivatives` holds every partial of *total* order up to the one
asked for, grouped by total order and then by the number of `v`
differentiations (`S_u, S_v, S_uu, S_uv, S_vv, ...`), and `get(i, j)`
indexes it. The cap of 16 is enforced once, in these containers, so a new
shape cannot forget it, and a bad order from an FFI caller is an error and
not an attempt to allocate that many vectors
([PR #3](../decisions.md#pr-3--2026-12-11)).

`Surface::normal` follows `S_u x S_v`. It is the surface's own orientation;
which side is solid is the face's `same_sense`, not the surface's (PR #3,
and [04-topology.md](04-topology.md)).

Saving is by closed record enums (`record.rs`: `CurveRecord`, `Curve2Record`,
`SurfaceRecord`, `FrameRecord`, `RangeRecord`), built back through each
shape's constructor so every check runs again. At this commit they live in
`geometry`; moving them to a `records` crate is planned, task 23a
([plan.md](../plan.md)), and
[PR #63](../decisions.md#pr-63--2026-12-12) records the decision.

## Breaks, one-sided derivatives, undefined normals

Added by task 21 ([PR #64](../decisions.md#pr-64--2026-12-12)).

**Sides.** `Side::{Before, After}` (`side.rs`) names a one-sided limit. The
trait methods `derivatives_from` and `breaks` have default bodies, so a
smooth shape (every analytic shape here) implements neither: the default
`derivatives_from` checks the arguments and returns `derivatives`. It fails
with `SideOutOfDomain` for `After` at the end or `Before` at the start.
Plain `derivatives` and `tangent` mean `After`, except at the domain end,
where they mean `Before` (`default_side`).

**Breaks.** `breaks()` lists the parameters strictly inside the domain where
*any* derivative up to order 16 may differ between the two sides. That is
wider than "not twice differentiable": a cubic spline's third-derivative
jump would otherwise go unlisted. The shape itself is continuous at a break.
`nurbs` is the only implementor that returns any, one per distinct interior
knot ([07-nurbs.md](07-nurbs.md)).

**Tangents.** The tangent is the direction of the first derivative that does
not vanish. Order `k` counts as vanishing when
`|C^(k)| * L^k / k! <= tol.linear()`, where `L` is the domain length; that is
the size of its term over the whole domain. Orders are tried up to 8
(`TANGENT_ORDER` in `side.rs`), stepping down if a shape rejects that order.
Going backwards from a point, the leading term of `C(u - h) - C(u)` is
`(-h)^k C^(k) / k!`, so on the `Before` side the sign is flipped when `k` is
even. If every order vanishes the tangent is `UndefinedTangent`. Rejected:
reporting a tangent as missing wherever `C'` is zero.

**Undefined normals.** `normal_is_undefined` (`normal_rule.rs`) is a
magnitude test:

    |S_u x S_v| * L  <=  tol * max|S_u| * max|S_v|

with `L` a characteristic size of the face, and `max|S_u|`, `max|S_v|` bounds
over the face, all held in a caller-supplied `NormalScale`. It is evaluated
with no division and with `<=`. A non-finite cross product, or a non-finite
or non-positive tolerance, gives "undefined". `Surface::checked_normal`
applies it on any surface; `Surface::normal` stays each implementor's own.
`NormalScale::from_samples` estimates the maxima on a grid and can miss a peak
between grid points; a caller who knows the maxima should use `new`.

The rule is a magnitude test, not an angle test, because at a sphere's pole
`S_u` and `S_v` stay perpendicular while both shrink to zero (PR #64,
[design.md](../design.md#nurbs-and-free-form-surfaces)). It is one free
function, so a different measure of face size changes one place.

## The shared shape checks

`crates/shape-checks` is an unpublished crate of test support
([PR #85](../decisions.md#pr-85--2026-12-12), task 22). It depends on
`geometry`, and the tests of `geometry` and `nurbs` depend on it. The checks
run against `dyn Curve` and `dyn Surface`, since that is how topology holds
shapes: `check_curve(c, max_order, box_looseness)` and `check_surface(...)`,
each with a `*_fault` form that returns the first fault instead of
panicking, so the checks can themselves be tested.

What a check does, per smooth piece (the intervals between `breaks()`):

1. Samples the piece: 32 evenly spaced parameters, plus both ends and the
   floats next to them.
2. Takes every value from the side that stays inside the piece
   (`derivatives_from`), so no difference straddles a knot.
3. Compares each derivative of order `k` with a finite difference of order
   `k - 1`, at every higher requested order too.
4. At each break, checks that the shape is continuous and that plain
   `derivatives` equals the `After` limit.
5. Checks the bounding box holds every sample and is not loose by more than
   the caller says, rejects an absurd order, and rejects parameters just
   outside and a whole domain length outside (where a shape that wrapped its
   parameter would wrongly succeed), plus infinities and NaN.
6. For surfaces, also checks the mixed partials from both directions and the
   normal against `S_u x S_v`. The normal check uses a fixed limit, not a
   scaled one
   ([enhancements.md](../enhancements.md#scaled-limits-in-the-remaining-shape-checks)).

The step and limit scale with the shape, from an error model written at the
top of `crates/shape-checks/src/lib.rs`: truncation about `h^2 |f'''| / 6`
and rounding about `eps (|f| + |x| |f'|) / h`. The two are equal at a step of
about `1.1e-5` of the piece length, so the step is `STEP_REL = 1e-5` times the
piece's length, and the limit is `SAFETY = 16` times a bound on the two
errors. Truncation is measured, as a third of the difference between the
same difference at steps `h` and `2h`, and capped at `TRUNCATION_CAP = 1e-8`
of the largest difference on the piece; the cap is what stops a missing
break from widening the limit enough to hide itself. A value passes if its
error is `<=` the limit; NaN never passes (`within`). The earlier fixed step
and limit failed a correct spline at a knot; PR #85 has the rejected fixed
values and the measured cap.

Orders are chosen per shape: the analytic shapes are checked to orders 3 to 5
in `crates/geometry/tests/shapes/`, and NURBS curves to order 6
(`crates/nurbs/tests/contract.rs`), since above that a finite difference is
less accurate than the derivative it checks
([PR #88](../decisions.md#pr-88--2026-12-12)).

## References

This chapter cites no outside paper. The rules in it are the kernel's own,
recorded in PRs #3, #4, #11, #44, #64 and #85. Where the decisions mention
other kernels (OpenCascade's explicit seams, ACIS's seamless cylinders,
OpenCascade's 1e100 "infinite" threshold, truck, fornjot and CGAL's circular
kernel), they are the prior-art notes in PR #4 and PR #44, which say they come
from public documentation and source browsing, not copied code. They have not
been re-checked for this guide (source to confirm).
