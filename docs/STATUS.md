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
- [ ] Phase 3, NURBS and fitting: 6 of 14 tasks done. Shapes can report
  breaks and one-sided derivatives, an undefined normal is decided by one
  rule, the shape checks scale to the shape and test each smooth piece in a
  shared test-support crate, the `nurbs` crate has knot vectors, NURBS curve
  points (de Boor) with basis values, and rational derivatives to order 16
  (`NurbsCurve` is a `Curve` and the p-curve `NurbsCurve2` a `Curve2`, with a
  break at each interior knot), and the `fit` crate has its tolerance,
  parameterization, a banded Givens QR solver with a rank check, and the
  Schoenberg-Whitney check; next: the records crate
- [ ] STEP track, AP242 export and import: 3 of 4 tasks done. The `step`
  crate writes Part 21 files, exports analytic bodies (lines, circles,
  planes, cylinders) as AP242, and reads any Part 21 file back into untyped
  instances; next: importing analytic bodies
- [ ] Later phases: not yet broken into tasks. Phases 4 and 5 have draft
  briefs in docs/drafts/, not approved

## Latest numbers

- 788 tests pass with `cargo test --all-features --workspace`, which CI runs.

## In progress

See the [open pull requests](https://github.com/blancoio/rcad-kernel/pulls).

## Changes to the API

- New crate `fit`: `FitTolerance`, `Parameterization` (`UNIFORM`,
  `CENTRIPETAL`, `CHORD_LENGTH`, `parameters`, `parameters_2d`),
  `BandedLeastSquares`, `Solution`, `RANK_RATIO_MIN`,
  `check_schoenberg_whitney`, `FitError`. Nothing else changed.
- New crate `nurbs`: `KnotVector`, `NurbsCurve` (`point_at`), `BasisValues`, `NurbsError`, `MAX_DEGREE`, `MAX_KNOT`. Nothing else changed.
- `nurbs`: `NurbsCurve` implements `Curve` (derivatives to order 16, a break at
  each distinct interior knot, the control points' box). New `NurbsCurve2`, the
  p-curve, with the same constructor and accessors, implements `Curve2` only.
  Evaluation errors become `GeometryError` through the traits. Nothing else
  changed.
- `Face::same_sense()` and `Body::set_face_sense()` are new, and `FaceRecord`
  has a new `same_sense` field, left out of JSON when `true` and read as `true`
  when absent (`#[serde(default, skip_serializing_if)]`), so existing JSON is
  unchanged. A new public field breaks code that builds a `FaceRecord` by hand.
- `validate()` now checks loop winding, with new faults `WrongLoopWinding` and
  `DegenerateLoop`. `Body::validate_structure()` is the old `validate()`, for
  bodies part-built with the Euler operators; `Body::from_record` uses it, so
  a record without senses still loads.
- `step::export_body(&Body, &ExportOptions)` is new: it writes a body as an
  AP242 file, and fails with `ExportError` on a shape with no record, or a body
  that is not exactly one shell. `step` now depends on `topology` and
  `geometry`. `StableId::get()` is new, so that IDs can be written into names.
