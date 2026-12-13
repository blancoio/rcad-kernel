# NURBS

Knot vectors, basis functions, de Boor evaluation, and (as they land) derivatives and surfaces.

**Status: first draft.**

Merged at this commit: the `nurbs` crate with `KnotVector`, `NurbsCurve`,
`NurbsCurve2`, basis values (task 24) and rational derivatives with the
`Curve` and `Curve2` implementations (task 25). Knot insertion and splitting
(task 26), surfaces (task 27) and surface operations, records and JSON
(task 28) are planned; see [plan.md](../plan.md). The crate depends on
`geometry` only, and is in `crates/nurbs/src/`.

## Knot vectors and spans

`KnotVector` (`knots.rs`) is a degree and a flat, non-decreasing list of
knots. `KnotVector::new` checks, in this order: degree from 1 to
`MAX_DEGREE` (25); at least `2 * (degree + 1)` knots; every knot finite and
at most `MAX_KNOT` (2^20, inclusive) in magnitude; non-decreasing; clamped at
both ends; and no interior knot repeated more than `degree` times.

The decisions behind these rules are in
[PR #84](../decisions.md#pr-84--2026-12-12), each with its rejected option.
The ones a reader needs:

- Knots are kept exactly as given, compared exactly, never rescaled. A
  p-curve shares its edge's parameter, so rescaling to `[0, 1]` would
  break that ([PR #11](../decisions.md#pr-11--2026-12-11)).
- Clamped means each end holds exactly `degree + 1` equal knots and the two
  end values differ, so a curve starts and ends at its end control points.
  Unclamped input is refused with `NotClamped`, not converted: conversion
  needs knot insertion and the control points, which is task 26 (planned).
  [design.md](../design.md#nurbs-and-free-form-surfaces) says other forms are
  "converted on input"; at this commit they are refused.
- An interior multiplicity of at most the degree keeps every curve
  continuous. A discontinuous curve would be modelled as two curves.
- `MAX_KNOT` exists because `ParameterRange::MAX_ANGLE` bounds angles only,
  and a spline parameter is often a length. 2^20 covers arc length over a
  model a kilometre across in millimetres, with a knot resolved to better
  than 3e-10.
- Degree 25 is the limit OpenCascade also uses, and keeps de Boor's scratch
  arrays on the stack.
- Failures are the crate's own `NurbsError` (`error.rs`), not
  `GeometryError`, whose variants describe radii and directions rather than
  knots.

The span lookup is `KnotVector::find_span`: the index `i` with
`knots[i] <= u < knots[i + 1]`, so a knot belongs to the span on its right,
except the last knot, which belongs to the last non-empty span. A span
between equal knots is empty and never returned. The implementation is a
binary search (`partition_point`) over the knots. NaN or an out-of-domain
parameter is an error. For one-sided derivatives there is also
`span_from(u, side)`, crate-private: `Before` returns the span with
`knots[i] < u <= knots[i + 1]`, so a knot belongs to the span on its left,
and at the first knot, where nothing lies before, it returns the first span.
`multiplicity(u)` counts equal knots, compared exactly.

## Basis functions

`KnotVector::basis_functions(u)` returns `BasisValues { span, values }`: the
`degree + 1` basis functions that are non-zero at `u`, `N[span - degree ..=
span]`, non-negative and summing to 1. `BasisValues::first()` is the index
of the control point that `values[0]` belongs to. The recurrence is the one
in *The NURBS Book* [1], algorithm A2.2, which the code names and which
[PR #84](../decisions.md#pr-84--2026-12-12) records. The crate-private
`basis_rows` keeps the values of every degree up to the curve's, which the
derivative code needs.

The values are returned as the short row, not a vector as long as the
control polygon with zeros, so the cost does not grow with the number of
control points. They exist for fitting ([08-fitting.md](08-fitting.md));
they are never used to evaluate a point, which de Boor does.

## De Boor in affine form

`NurbsCurve` (`curve.rs`) and `NurbsCurve2` (`curve2.rs`, the p-curve, over
`Point2`) each wrap a private `Core<P, N>` (`shared.rs`) holding the knots,
the control points and the weights. Checks, evaluation and derivatives exist
once, over the dimension `N`.

Control points and weights are stored as a pair, never pre-multiplied, so a
position reads back exactly. Weights must be strictly positive and finite
(`InvalidWeight` otherwise). A negative weight takes a curve outside its
control points and makes its bounding box wrong; `phase-3.md` records a
quadratic with weights `1, -0.3, 1` reaching `-0.43` from points `0, 1, 0`
([drafts/phase-3.md](../drafts/phase-3.md)).

`point_at` finds the span and runs `deboor::evaluate` (`deboor.rs`). It is
de Boor's algorithm [1] on the rational curve, in *affine form*. Ordinary
de Boor on homogeneous points blends `(w P, w)` linearly. Here each step
instead computes the blended weight and a convex coefficient:

    w     = (1 - alpha) w0 + alpha w1
    beta  = alpha w1 / w
    P     = (1 - beta) P0 + beta P1

which is the same blend, divided through by `w`. Two consequences:

- every step is a convex combination of points, so the result stays in the
  control points' hull and no weighted sum can overflow;
- at `alpha` of exactly 0 or 1, `beta` is exactly 0 or 1, so an end parameter
  returns its end control point bit for bit.

If the weights are so small that their sum underflows, the result is not
finite and `point_at` returns `Overflow`
([enhancements.md](../enhancements.md#weights-that-underflow-in-point-evaluation)).
The decision and its revisit condition (profile before switching to the
homogeneous form, since exact ends would be lost) are in PR #84.

Accuracy: the test of the rational quarter arc is at 1e-15, and the arc near
3.13 rad uses 1e-13 because the middle weight is about 1/1000 there; PR #84
records both. The rational arc used as the oracle has control points
`(1, 0)`, `(1, tan(phi/2))`, `(cos phi, sin phi)` with weights
`1, cos(phi/2), 1` ([plan.md](../plan.md), task 24).

## Rational derivatives (task 25)

[PR #88](../decisions.md#pr-88--2026-12-12). `NurbsCurve` implements `Curve`
and `NurbsCurve2` implements `Curve2` only, so a p-curve cannot be passed
where a model-space curve is wanted; a `compile_fail` doctest on
`NurbsCurve2` shows it. They are separate public types over one private core,
rather than one generic public type.

Derivatives are computed by the quotient-rule recurrence on the homogeneous
curve, for every order up to `MAX_DERIVATIVE_ORDER` (16) whatever the
degree. A polynomial's derivatives vanish above its degree; a rational
curve's do not, so there is no degree-based cap. On each span the curve is
`C = A / W`, with `A = sum N_i w_i P_i` and `W = sum N_i w_i` both
polynomial. Their derivatives come from differenced control points, with
scale `(p - k + 1) / (t[g + p + 1] - t[g + k])`, evaluated with the basis
values of the lower degree ([1], chapters 3 and 4, as the code comments
cite). Then Leibniz's rule on `A = W C` gives

    C^(k) = ( A^(k) - sum_{i=1..k} binom(k, i) W^(i) C^(k-i) ) / W

(`Core::derivatives` in `shared.rs`). Two changes keep numbers small without
changing any derivative: the local weights are divided by their largest, and
the local points are taken relative to the first. Cost is
`O(p^2 + order^2)` per call (PR #88).

Details that follow the trait contract ([06-curves-and-surfaces.md](06-curves-and-surfaces.md)):

- **Breaks.** `breaks()` is every distinct interior knot, whatever its
  multiplicity (`Core::breaks`). `Before` at a knot uses the span ending
  there. A knot that could be removed without changing the curve is still a
  break; the alternative would make the break list depend on a tolerance
  ([enhancements.md](../enhancements.md#breaks-at-removable-knots)).
- **The reported point** is always the one de Boor gives, from the span
  `find_span` picks, so it matches `evaluate` bit for bit from either side.
  Only the derivatives use the requested side's span.
- **Errors.** `NurbsError` becomes `GeometryError` through a private
  `EvalError` with two variants (out of domain, overflow), the only failures
  evaluation has. There is no `From<NurbsError> for GeometryError`, since it
  would have to map construction faults onto variants that do not describe
  them.
- **Bounding box.** `NurbsCurve::bounding_box` is the box of the control
  points, which holds the curve because weights are positive. It can be much
  larger than the curve
  ([enhancements.md](../enhancements.md#a-tighter-box-for-nurbs-curves)).
  `NurbsCurve2` has none, as `Curve2` has no box.
- **Checks.** The shared shape checks run on NURBS curves to order 6
  (`crates/nurbs/tests/contract.rs`); higher orders are tested against closed
  forms (`crates/nurbs/tests/derivatives.rs`). PR #88 records measured error
  against exact rational arithmetic: within 8e-15 at every order to 16 on the
  arc, and within 7.4e-16 at order 2 with a weight ratio of 1:1e4.

## Surfaces and operations (tasks 26-28)

Planned, not merged. [plan.md](../plan.md) gives the tasks:

- task 26: knot insertion with shape unchanged, splitting and restriction
  (trimming inserts knots rather than adding a domain field), and conversion
  of unclamped input to clamped;
- task 27: `NurbsSurface` with separate degrees and knots in `u` and `v`,
  partial derivatives to the cap, the normal under the shared
  undefined-normal rule, and `impl Surface`;
- task 28: curves at constant `u` or `v`, surface knot insertion, and
  records and JSON, which depends on task 23a moving records to a `records`
  crate;
- task 29: measuring G2 across a boundary.

Degree elevation, knot removal and exact `Line`/`Circle` to NURBS conversion
are deferred to phase 4.

## References

1. L. Piegl and W. Tiller, *The NURBS Book*. Named in
   [design.md](../design.md#references) and cited by name in the source
   (`knots.rs`: algorithm A2.2; `shared.rs`: chapters 3 and 4; chapter 5 for
   knot removal in enhancements.md). Not opened for this guide: algorithm and
   chapter numbers are as the source and decisions log state them, edition
   and publisher (source to confirm).

The affine form of de Boor's step is the kernel's own rewriting of the
homogeneous blend, checked by algebra here and by the tests in
`crates/nurbs/tests/`. The error figures are measurements recorded in
PR #84 and PR #88, not from a paper. The claim that OpenCascade caps degree
at 25 is as stated in PR #84 and design.md (source to confirm).
