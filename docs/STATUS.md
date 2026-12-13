# Status

Every pull request into `main` updates this file. Keep one short line per item.
The task checklist is [plan.md](plan.md). How to use the kernel as it
stands is in [usage.md](usage.md).

## Milestones

- [x] Phase 1, scaffolding, primitives and structure: 17 of 17 tasks done
- [x] Phase 2, exact arithmetic: 6 of 6 tasks done. Orientation and vertex
  coincidence are exact, `validate()` and `Line::between` agree on
  coincidence, the audit of `f64` comparisons found none to move, and
  `validate()` checks each loop's winding exactly, given a per-face sense
- [ ] Phase 3, NURBS and fitting: 3 of 14 tasks done. Shapes can report
  breaks and one-sided derivatives, an undefined normal is decided by one
  rule, and the records live in their own `records` crate; next: scaled
  shape checks
- [ ] STEP track, AP242 export and import: 1 of 4 tasks done. The `step`
  crate writes Part 21 files with an AP242 header and units context; next:
  exporting analytic bodies
- [ ] Later phases: not yet broken into tasks. Phases 4 and 5 have draft
  briefs in docs/drafts/, not approved

## Latest numbers

- 563 tests pass with `cargo test --all-features --workspace`, which CI runs.

## In progress

See the [open pull requests](https://github.com/blancoio/rcad-kernel/pulls).

## Changes to the API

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
- `Face::same_sense()` and `Body::set_face_sense()` are new, and `FaceRecord`
  has a new `same_sense` field, left out of JSON when `true` and read as `true`
  when absent (`#[serde(default, skip_serializing_if)]`), so existing JSON is
  unchanged. A new public field breaks code that builds a `FaceRecord` by hand.
- `validate()` now checks loop winding, with new faults `WrongLoopWinding` and
  `DegenerateLoop`. `Body::validate_structure()` is the old `validate()`, for
  bodies part-built with the Euler operators; `Body::from_record` uses it, so
  a record without senses still loads.
