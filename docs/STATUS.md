# Status

Every pull request into `main` updates this file. Keep one short line per item.
The task checklist is [plan.md](plan.md). Known limits and possible
improvements are in [enhancements.md](enhancements.md). How to use the kernel as it
stands is in [usage.md](usage.md).

## Milestones

- [x] Phase 1, scaffolding, primitives and structure: 17 of 17 tasks done
- [x] Phase 2, exact arithmetic: 6 of 6 tasks done. Orientation and vertex
  coincidence are exact, `validate()` and `Line::between` agree on
  coincidence, the audit of `f64` comparisons found none to move, and
  `validate()` checks each loop's winding exactly, given a per-face sense
- [x] Phase 3, NURBS and fitting: 14 of 14 tasks done. Shapes can report
  breaks and one-sided derivatives, an undefined normal is decided by one
  rule, the shape checks scale to the shape and test each smooth piece in a
  shared test-support crate, the `nurbs` crate has knot vectors, NURBS curve
  points (de Boor) with basis values, and rational derivatives to order 16
  (`NurbsCurve` is a `Curve` and the p-curve `NurbsCurve2` a `Curve2`, with a
  break at each interior knot), and the `fit` crate has its tolerance,
  parameterization, a banded Givens QR solver with a rank check, and the
  Schoenberg-Whitney check. The records live in their own `records` crate.
  A curve can have knots inserted, be split, be restricted to a range, and be
  made from unclamped knots. The shape checks accept a correct surface with
  breaks, which NURBS surfaces need. A curve can be fitted through
  every point, or near points by least squares on given knots, with its ends fixed.
  A curve can also be fitted to a tolerance: knots are added where it is worst
  until every point is within it, or the error says why it stopped. Its distance
  from the chords between its data points can be bounded, and several curves can
  be fitted to a tolerance on shared knots, as a loft needs.
  A NURBS surface can be built, gives points, partials to order 16 and a
  normal, takes weights of any size, and is a `Surface`, so it can be a face's
  surface. It takes a knot in `u` or `v` without changing shape, and gives its
  curve at constant `u` or `v`. A body with spline curves, p-curves and surfaces
  saves and loads, bit for bit for the splines. The largest difference in
  curvature between two surfaces along a shared boundary can be measured at sample
  points. A surface can be fitted to a grid of points, on given knots or to a
  tolerance. A corpus of hard inputs for fitting records what the fits do now,
  wrong answers included
- [x] STEP track, AP242 export and import: 4 of 4 tasks done. The `step`
  crate writes Part 21 files, exports analytic bodies (lines, circles,
  planes, cylinders) as AP242, reads any Part 21 file into untyped
  instances, and imports the bodies it exports, with p-curves worked out
  and gaps checked at a 1e-4 mm import tolerance. Import now accepts
  full-turn cylinders whose seam is off by rounding or a gap under the
  tolerance, and placements with an omitted (`$`) axis or reference direction,
  which gets the kernel's own default
- [ ] Shared tracks, for phases 4 and 5: 4 of 35 tasks done. The
  `kernel` crate, where operations on whole bodies will go, has the change
  report that each of them will return, with its checker (P6-1, first half).
  The test-support crate `test-bodies` (S2) builds a block, a block with a
  blind hole, a cylinder and half a cylinder, with their counts, area and volume.
  B1 lets a halfedge have no face: the type and its callers change, but no
  operator can make one yet. The arc box code of `Circle` is now shared with `Ellipse`,
  a curve with a frame, two radii and the ellipse's own angle as its parameter,
  with its record. STEP export refuses it by name (`ExportError::Unsupported`)
  until G9. G3 adds `Ellipse2`, its p-curve, and `validate()` now judges the
  winding of a loop of one `Ellipse2` edge, exactly. `Curve2Record::build` now
  takes a `Tolerance`, which is breaking
- [ ] Phase 4, construction operations: 8 of 34 tasks done. P4-1: lines and circles
  become splines with their p-curves on a plane, and the map between a
  circle's spline parameter and its angle is public. P4-2 is done: a
  curve or p-curve can be reversed on its own domain, two curves that meet end
  to start can be joined into one, and a closed curve can be made to start at
  another point. P4-3 is done: a knot can be removed from a curve within a
  bound on the change. P4-4 is done: a curve or p-curve can be raised by
  one degree, with a bound on the change. The bound grows with the degree and
  the number of interior knots (about 1e-4 at degree 8 with 10 knots), and a
  high degree with several knots and uneven weights can be refused with
  `ElevationFailed`. P4-5 is done: the creases of a curve or a surface are found,
  and the curve or surface is cut along them.
  No operation on bodies is written yet. P4-7 is done:
  the `construct` crate pushes a line, a circle or a spline along a direction.
  A line gives a plane, a circle along its axis a cylinder, anything else a
  spline surface, each with the map from the profile's parameter and the
  distance to the surface's `(u, v)`. P4-10 is done: curves can be given one
  domain (the first curve's), one degree (the highest) and one knot vector,
  with first and last weights of exactly 1, and a ruled surface built between
  two of them. Knots closer than 2^-44 of the domain count as one. Curves whose
  end weights differ, an open curve with a closed one, and an interior knot
  that close to an end are refused. A ruled surface is always a spline.
  P4-13 is done: `loft` fits a surface through a row of sections, one
  spline surface per segment, meeting every section within rounding and
  copying the first and last as the end rows. The sections are made compatible
  first, and each column is interpolated in weighted coordinates, so circles of
  different weights are met as circles. Parameters and knots across the
  sections are the same for every segment, so neighbouring surfaces share their
  boundary bit for bit. The joints between a section's segments are checked and
  made exact. `fit` gains `Parameterization::parameters_from_distances`.
  P4-14 is built but not yet ticked: `loft_sections` splits a loft at the
  sections marked sharp (`LoftSection::sharp`), one `Loft` per piece, and the
  sharp section is the last row of one piece and the first of the next, bit for
  bit, because each segment's curves are made compatible once across all
  pieces. The first or last section can be a point (`LoftSection::point`): that
  row is the point in every control point with the neighbour's weights, so a
  circle and a point give a cone, and `Loft::collapsed` says which ends are
  points. A sharp flag at an end and a point anywhere else are errors. The box
  waits for the smoothness check against `geometry::tangent_mismatch` (P4-6),
  which is not in this branch yet.
- [ ] Phase 5, boolean operations: 44 tasks planned for the first version, none
  started
- [ ] Later phases (features, feature tree, tessellation): designed in
  design.md, not yet broken into tasks in plan.md. They have draft briefs in
  docs/drafts/

## Latest numbers

- 2186 tests pass with `cargo test --all-features --workspace`, which CI runs
  (counted with `--release`; the count is the same).
- The coincidence check in `validate_structure()` is no longer cubic in a
  cluster of coincident vertices: 16000 at one point take 4 ms (release), not
  hours; a cluster of distinct ones is quadratic. Same answers, same vertex.

## In progress

See the [open pull requests](https://github.com/blancoio/rcad-kernel/pulls).

## Changes to the API

- `construct`: `loft_sections`, `LoftSection` (`curves`, `sharp`, `point`) and
  `CollapsedSides` are new, and `Loft` gains the field `collapsed`. Breaking
  for anyone who builds a `Loft` by hand (a struct literal needs `collapsed`),
  and for a `match` that lists every variant: `ConstructError` gains
  `SharpEndSection` and `InnerPointSection`. `NoSegments` now also covers a
  loft with no curve section, and its message reads "no section has any
  segments". `loft` keeps its signature and returns the same loft as before,
  with `collapsed` false at both ends.
- `construct`: `loft`, `Loft` and `LoftOptions` are new, and `construct` now
  depends on `fit`. Breaking for a `match` that lists every variant:
  `ConstructError` gains `TooFewSections`, `NoSegments`,
  `SegmentCountMismatch`, `InvalidDegree`, `SectionsTooClose`,
  `NonPositiveWeight`, `SectionNotJoined` and `Fit`.
- `fit`: `Parameterization::parameters_from_distances` is new. Breaking for a
  `match` that lists every variant: `FitError` gains `InvalidDistance`.
  `parameters` and `parameters_2d` give the same results as before.
- `construct`: `make_compatible`, `CompatibleCurve`, `DomainMap`, `KNOT_MERGE`,
  `ruled` and `RuledSurface` are new. Breaking for a `match` that lists every
  variant: `ConstructError` gains `NoCurves`, `UnequalEndWeights`,
  `MixedClosure` and `KnotAtEnd`. Nothing else changed.
- New crate `construct`: `extrude_line`, `extrude_circle` and `extrude_spline`,
  with `Extrusion`, `ExtrudedSurface`, `ParameterMap` and `ConstructError`.
  Nothing else changed.
- `nurbs`: `find_creases`, `break_angle`, `angle_between`, `Crease` and
  `CreaseError` are new, with `NurbsCurve::split_at_creases`.
  `find_surface_creases`, `SurfaceCrease`, `SurfaceCreases`,
  `SurfaceDirection` and `CREASE_SAMPLES_PER_SPAN` are new, with
  `NurbsSurface::split_at_creases`, `split_at_u` and `split_at_v`. Nothing
  else changed.
- `geometry` and `records`: `Ellipse` and `Ellipse2` are new. Breaking:
  `Curve2Record::build` takes a `Tolerance`, and a `match` that lists every
  variant of `CurveRecord` or `Curve2Record` needs an arm for `Ellipse` or
  `Ellipse2`.
- `nurbs`: `elevate_degree` on `NurbsCurve` and `NurbsCurve2` is new, with
  `DegreeElevation`. Breaking for a `match` that lists every variant:
  `NurbsError` gains `ElevationFailed`. Nothing else changed.
- `nurbs`: `remove_knot` on `NurbsCurve` and `NurbsCurve2` is new, with
  `KnotRemoval`. Breaking for a `match` that lists every variant: `NurbsError`
  gains `InvalidTolerance`. Nothing else changed.
- `nurbs`: `reversed`, `join` and `with_start` on `NurbsCurve` and `NurbsCurve2`
  are new. Breaking for a `match` that lists every variant: `NurbsError` gains
  `KnotsCollide`, `DegreeMismatch`, `JoinGap`, `NotClosed`, `UndefinedTangent`
  and `Crease`. Nothing else changed.
- `fit`: `approximate_surface` and `approximate_surface_control_points` are new,
  with `SurfaceLimits`, `SurfaceApproximation` and `GridApproximation`. They add
  knots in either direction until a surface is within a tolerance of every point
  of a grid. Breaking for a `match` that lists every variant: `FitError` gains
  `SurfaceToleranceNotMet`, and `ParameterFault` gains `NonFinite` and
  `EmptyDomain`. Nothing else changed.
- `fit`: `least_squares_surface` and `least_squares_surface_control_points` are
  new: the surface on given knots nearest to a grid of points. Breaking for a
  `match` that lists every case: `ParameterFault` gains `NotSorted`,
  `OutOfDomain`, `SchoenbergWhitney` and `RankDeficient`. Nothing else changed.
- `fit`: `grid_parameters` is new, with `GridParameters`, `Direction` and
  `ParameterFault`. It gives a grid of points one list of parameters in each
  direction. Breaking for a `match` that lists every variant: `FitError` gains
  `GridCountMismatch`, `CollapsedGrid` and `GridParameters`. Nothing else changed.
- `geometry`: new `curvature_mismatch`, with `BoundarySide`, `PathSide`,
  `CurvatureMismatch` and `WorstSample`: the largest difference in normal
  curvature found along a shared boundary. Breaking for a `match` that lists
  every variant: `GeometryError` gains `BoundaryGap`. Nothing else changed.
- `geometry`: new `NormalCurvatures` (`new`, `reversed`, `largest_difference`):
  the normal curvatures of a surface at a point. Nothing else changed.
- `fit`: `approximate_curves_shared`, `approximate_curves_shared_2d` and
  `approximate_shared_control_points` are new, with `PointSet3`, `PointSet2`,
  `RowSet`, `SharedCurves`, `SharedCurves2` and `SharedApproximation`. They fit
  several curves on one knot vector, each to its own points. `FitError` gains
  nothing: `NoCurves` and `DomainMismatch` (added with the approximation) can now
  be returned. Nothing else changed.
- `fit`: `curve_sag_bound` and `curve_sag_bound_2d` are new: an upper bound, to
  rounding, on how far a curve is from the straight lines between its data
  points. It is separate from the approximation, and does not decide whether one
  succeeds. Nothing else changed.
- `fit`: `approximate_curve`, `approximate_curve_2d` and
  `approximate_control_points` are new, with `ApproximationLimits`,
  `CurveApproximation`, `CurveApproximation2`, `RowApproximation` and
  `StopReason`. They add knots where a fit is worst until every point is within
  a tolerance. Breaking for a `match` that lists every variant: `FitError` gains
  `EmptyDomain`, `ToleranceNotMet`, `NoCurves` and `DomainMismatch`. Nothing else
  changed.
- `records`: new `SurfaceRecord::NurbsSurface`, with JSON kind `NurbsSurface`.
  Breaking: a `match` that lists every variant needs one more arm, and
  `SurfaceRecord` is no longer `Copy`. Existing JSON is unchanged, and a program
  from before this change refuses a file with one. `step`: a face on a
  `NurbsSurface` now gives `ExportError::Unsupported`, not `NoRecord`. Nothing
  else changed.
- `nurbs`: `NurbsSurface::{insert_knot_u, insert_knot_v, curve_at_u, curve_at_v}`
  are new. The first two add a knot and leave the shape alone; the others give
  the `NurbsCurve` at a constant parameter. No new error variant. Nothing else
  changed.
- Breaking: `CurveRecord::build`, `SurfaceRecord::build` and
  `Curve2Record::build` return `RecordError`, not `GeometryError`. New
  `records::RecordError` (`Geometry`, `Nurbs`; non-exhaustive), with `Display`,
  `Error` and `From` for both. `topology::LoadError::Geometry` holds a
  `RecordError` and converts from it; its text is unchanged. `CurveRecord`,
  `Curve2Record`, `EdgeRecord` and `HalfEdgeRecord` are no longer `Copy`.
  `records` now depends on `nurbs`.
- `records`: new `KnotVectorRecord`, `CurveRecord::NurbsCurve` and
  `Curve2Record::NurbsCurve2`. A `match` that lists every variant needs one more
  arm. JSON: new kinds `NurbsCurve` and `NurbsCurve2`; existing JSON is
  unchanged, and a program from before this change refuses a file with one.
- `step`: new `ExportError::Unsupported { kind, shape, id }`, for a shape that is
  saved but that export cannot write yet. A `NurbsCurve` edge now gives it.
  Nothing else changed.
- Breaking: `CurveRecord`, `SurfaceRecord`, `Curve2Record`, `RangeRecord` and
  `FrameRecord` move from `geometry` to the new `records` crate (import path
  only; names, fields and JSON are unchanged). `Curve::record()`,
  `Curve2::record()` and `Surface::record()` are gone, replaced by
  `CurveRecord::of(&dyn Curve)`, `Curve2Record::of` and `SurfaceRecord::of`,
  which return `None` for a shape they do not know. Each shape trait has a
  required method `as_any(&self) -> &dyn Any`, so implementors must be
  `'static`; a shape from outside the crate must add it. `geometry`'s `serde`
  feature now covers only points, vectors and `Winding`; `topology`'s `serde`
  feature turns on `records/serde`. Added: `Line::{origin, direction}`,
  `Line2::{origin, velocity}`, `Circle2::{centre, start, winding}`,
  `Plane::frame`, `Cylinder::{frame, radius}`, and `Circle::{frame, radius}`
  are now public.
- `topology`: `StableId::new(u64)`, `IdSource::last()` and
  `IdSource::next_id()` are new or newly public, so that import can restore
  IDs and give fresh ones. Nothing else changed.
- `Face::same_sense()` and `Body::set_face_sense()` are new, and `FaceRecord`
  has a new `same_sense` field, left out of JSON when `true` and read as `true`
  when absent (`#[serde(default, skip_serializing_if)]`), so existing JSON is
  unchanged. A new public field breaks code that builds a `FaceRecord` by hand.
- `validate()` now checks loop winding, with new faults `WrongLoopWinding` and
  `DegenerateLoop`. `Body::validate_structure()` is the old `validate()`, for
  bodies part-built with the Euler operators; `Body::from_record` uses it, so
  a record without senses still loads.
- `nurbs`: added `NurbsSurface`, with `new`, accessors and `point_at`.
- `fit`: added `interpolate_curve`, `interpolate_curve_2d`,
  `interpolate_control_points`, `interpolation_knots` and
  `INTERPOLATION_RESIDUAL_MAX`. `FitError` gains `NonFiniteParameter`,
  `RepeatedParameter`, `TooFewConditions`, `ConditionCountMismatch`,
  `EndParameterMismatch` and `NotInterpolated`.
- `fit`: added `least_squares_curve`, `least_squares_curve_2d`,
  `least_squares_control_points` and `EndCondition`. Breaking for a `match` that
  lists every variant: `FitError` gains `PointCountMismatch`,
  `TooManyDerivatives`, `TooManyEndConditions`, `NonFiniteStart`, `NonFiniteEnd`
  and `Nurbs`.
- New crate `fit`: `FitTolerance`, `Parameterization` (`UNIFORM`,
  `CENTRIPETAL`, `CHORD_LENGTH`, `parameters`, `parameters_2d`),
  `BandedLeastSquares`, `Solution`, `RANK_RATIO_MIN`,
  `check_schoenberg_whitney`, `FitError`. Nothing else changed.
- `step::export_body(&Body, &ExportOptions)` is new: it writes a body as an
  AP242 file, and fails with `ExportError` on a shape with no record, or a body
  that is not exactly one shell. `step` now depends on `topology` and
  `geometry`. `StableId::get()` is new, so that IDs can be written into names.
- `step::import_body(&Part21File, &ImportOptions, IdSource)` is new: it builds
  the body in a file and returns an `ImportedBody` (the body, its tolerance,
  and an `IdOrigin` saying whether its stable IDs were restored from the file
  or fresh), or an `ImportError` naming an entity's keyword and instance. Also
  new: `ImportOptions`, `IMPORT_LINEAR_TOLERANCE_MM`. `step` now depends on
  `numeric` directly.
- New crate `nurbs`: `KnotVector`, `NurbsCurve` (`point_at`), `BasisValues`, `NurbsError`, `MAX_DEGREE`, `MAX_KNOT`. Nothing else changed.
- `nurbs`: `NurbsCurve` implements `Curve` (derivatives to order 16, a break at
  each distinct interior knot, the control points' box). New `NurbsCurve2`, the
  p-curve, with the same constructor and accessors, implements `Curve2` only.
  Evaluation errors become `GeometryError` through the traits. Nothing else
  changed.
- `nurbs`: `point_at` now handles any positive finite weights, including subnormal, near-`MAX` and weights further apart than an `f64` ratio can hold (ordinary weights give the same bits as before); enhancements.md lists what is still off at extreme values. Derivatives now do too, where they gave `Overflow` or a wrong number for weights over about 250 decades apart; `Overflow` now means a derivative, or the terms it is summed from, is too large for an `f64`. `fit`: `BandedLeastSquares::new` returns the new `FitError::ShapeTooLarge` for a size that overflows or cannot be allocated, instead of panicking; `RankDeficient` names the first column when the smallest diagonals tie. Nothing else changed.
- `nurbs`: `NurbsCurve::insert_knot(u, times)` and `NurbsCurve2::insert_knot` are new. `NurbsError` gains `KnotNotInside` and `WeightsTooFarApart`, so a `match` that lists every variant needs two more. Nothing else changed.
- `nurbs`: `NurbsCurve::{split, restrict, from_unclamped}` and the same on `NurbsCurve2` are new. `NurbsError` gains `EmptyDomain`, so a `match` that lists every variant needs one more. Nothing else changed.
- New crate `kernel`, over `topology`. It is empty. Nothing else changed.
- `kernel`: `Report`, `Entry`, `Fate`, `Kind`, `EntityRef`, `Inventory` and
  `ReportError` are new: the change report and its checker, `Report::check`.
  The crate was empty. Nothing else changed.
- New crate `test-bodies`, for tests, never published: `block`, `block_with_blind_hole`,
  `cylinder` and `half_cylinder` each give a `TestBody`: a body and its `Facts`
  (counts, area and volume), at a placement given as a `Frame` and a `Tolerance`.
  Sizes go up to `MAX_MM`. Nothing else changed.
- Breaking: `HalfEdge::parent_loop()` and `HalfEdge::pcurve()` return `Option`,
  `None` for a free halfedge (one with no face on its side), which nothing can
  make yet. `TopologyError::FreeHalfEdge` is new; the Euler operators and
  `Body::record` return it for a free halfedge. Records and JSON are unchanged.
- `nurbs`: `NurbsSurface` implements `Surface`. Partials to order 16 for any degrees, a break at each distinct interior knot, `normal` along `S_u x S_v` (`UndefinedNormal` at a zero partial or a sine of 16 EPSILON or less), and the control points' box. `checked_normal` is the trait's own. At first, weights more than 2^100 apart gave `Overflow`; the next entry removes that. The record came later too (see `SurfaceRecord::NurbsSurface`, above). Nothing else changed.
- `nurbs`: `NurbsSurface` derivatives and normals now handle any positive finite weights, including subnormal and near-`MAX` ones and weights further apart than an `f64` ratio can hold; ordinary weights give the same bits as before. They returned `Overflow` for weights over 2^100 apart; now `Overflow` means a partial, or the terms it is summed from, is too large for an `f64`. Nothing else changed.
- `nurbs`: `NurbsCurve::from_line` and `NurbsCurve::from_circle` are new, and so is `AngleMap` (`from_circle`, `domain`, `joins`, `angle_at`, `parameter_at`). A circle's spline has the circle's domain but not its angle as parameter; `AngleMap` converts. `nurbs` uses `numeric` in its tests. Nothing else changed.
- `nurbs`: `NurbsCurve::from_line_on_plane` and `NurbsCurve::from_circle_on_plane` are new: they give a line or circle as a spline with its p-curve on a plane, from a `Frame` and a `Tolerance`. Breaking for a `match` that lists every variant: `NurbsError` gains `NotOnPlane`. `nurbs` now depends on `numeric` directly. Nothing else changed.
