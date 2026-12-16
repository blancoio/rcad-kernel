# Progress

What each part of rcad does today, and how well that is checked. The README's
status table and progress map summarise this page. Task-by-task progress is in
[plan.md](plan.md), and release-by-release progress in [STATUS.md](STATUS.md).

Each state below rests on a test in the repository, cited in the Evidence
column, on commit `1a8bd71` of `gpullela/dev`, where CI passed. Where nothing
measures a feature, it is marked unchecked rather than guessed.

## States

| State | Square | Meaning |
|---|:-:|---|
| verified | 🟩 | A test under a crate's `tests/` checks it against a reference independent of the code under test: a closed-form value, exact arithmetic, values worked by hand, or the independent measure in `test-bodies`. |
| unchecked | 🟨 | The code exists, but its tests only check rcad against itself: a round trip through rcad's own writer and reader, or agreement with another part of rcad. |
| partial | 🟧 | Part of the planned scope is coded; the rest waits on the open tasks named in the Plan column. |
| broken | 🟥 | A test or corpus records wrong answers on purpose, or [enhancements.md](enhancements.md) says it gives wrong results. |
| missing | ⬜ | No code yet. |

No STEP file written by rcad has been opened by a STEP reader from outside
rcad, and no check against ISO 10303-242 has been run. So every STEP export
feature is unchecked, splines (#259) included, even where a test checks the
written numbers against its own evaluator.

## Score

Weights: verified 1, unchecked ½, partial ¼, broken and missing 0. An area's
score is the mean weight of its features, and the overall score is the mean
of the areas, so every area counts the same however many rows it has. A test
in `crates/topology/tests/progress_map.rs` works the score and the README's
map out from the table below, and fails if either is out of date.

Overall score: 55%.

## Features

| Area | Feature | Plan | State | Evidence |
|---|---|---|---|---|
| Geometry | Lines and planes (evaluate, derivatives, normals, boxes, moves) | 4, 6a (Line2) | verified | `crates/geometry/tests/moved_curves.rs:141` |
| Geometry | Circles, arcs and cylinders | 5, 6a (Circle2) | verified | `crates/geometry/tests/shapes/circle.rs:108` |
| Geometry | Ellipses (3D and 2D) | G3 (Ellipse, Ellipse2) | verified | `crates/geometry/tests/shapes/ellipse.rs:141` |
| Geometry | Cone | G5 | verified | `crates/geometry/tests/shapes/cone.rs:332` |
| Geometry | Sphere | G6 (open) | partial | `crates/geometry/tests/shapes/sphere.rs:322` |
| Geometry | Torus | G7 | verified | `crates/geometry/tests/shapes/torus.rs:198` |
| Geometry | Closed-form p-curves (plane, cylinder, cone, sphere, torus) | G4, 6a | unchecked | `crates/geometry/tests/closed_form_pcurve.rs:1` |
| Geometry | Seam placement shared by all periodic surfaces | G8 (open) | partial | `docs/plan.md:1035` |
| B-rep | Halfedge structure and Euler operators (MEV/MEF etc., genus operators) | 6, 7, 8, 9, P4-20 | verified | `crates/topology/tests/box.rs:350` |
| B-rep | validate() and validate_structure(), including vertex coincidence | 10 | verified | `crates/topology/tests/validate.rs:107` |
| B-rep | Free halfedges and body kind | B1, B2, B4 (B7 open) | partial | `crates/topology/tests/free_halfedges.rs:1` |
| B-rep | Remove faces, cap boundary | B3 | verified | `crates/topology/tests/remove_face.rs:1` |
| B-rep | Invert a body | S1 | verified | `crates/topology/tests/invert.rs:121` |
| B-rep | Tolerance per vertex and edge (storage, growth limit, mixed-tolerance checking) | T1, T2 (T3 open) | partial | `crates/topology/tests/entity_tolerance.rs:1` |
| Exact tests, area, volume | Exact orientation (orient2d, orient3d) | 15, 16 | verified | `crates/numeric/tests/orientation.rs:353` |
| Exact tests, area, volume | Exact vertex coincidence (numeric predicate, validate() and Line::between) | 17, 18 | verified | `crates/numeric/tests/coincidence.rs:193` |
| Exact tests, area, volume | Loop winding check in validate(): straight-sided loops (orient2d at lowest corner) and face sense | 19, 20 | verified | `crates/topology/tests/winding.rs:208` |
| Exact tests, area, volume | Loop winding for arcs, ellipses and splines (signed area with a rounding bound, LoopTooThin) | S8a, S8b; S8, P4-19 (open) | partial | `crates/topology/tests/winding_arcs.rs` |
| Exact tests, area, volume | Area of faces, shells and bodies (face_area, shell_area, area) | M1a, M1b | verified | `crates/topology/tests/area.rs:60` |
| Exact tests, area, volume | Volume of shells and bodies (shell_volume, volume), sign for inverted bodies, typed error for open shells and sheets | M1a, M1b | verified | `crates/topology/tests/volume.rs:66` |
| Exact tests, area, volume | Solid faces outward (each outer shell has positive volume, in validate_geometry) and a function for each shell's signed volume | S9 (open) | missing | `docs/plan.md:1268` |
| Saving and loading | Geometry records for curves and surfaces (lines, arcs, ellipses, planes, cylinders, cones, tori, p-curves): save constructor inputs, rebuild through constructors, JSON | 11a, 23a, G3, G5, G7 | unchecked | `crates/records/tests/records.rs:535` |
| Saving and loading | Spline records (NurbsCurve, NurbsCurve2, NurbsSurface): bit-for-bit rebuild and JSON round trip | 23a, 28 | unchecked | `crates/records/tests/nurbs.rs:287` |
| Saving and loading | Body records: save and load a body by stable ID (box, cylinder, sheets), kind and free halfedges, JSON fixtures | 11b, 12, 13, B2, B4 | unchecked | `crates/topology/tests/examples.rs:31` |
| Saving and loading | Strict load: checking a loaded body in full (winding) when loading | 11b | partial | `docs/enhancements.md:313` |
| NURBS | NURBS curve construction and evaluation (de Boor, knot vectors, basis) | 24 | verified | `crates/nurbs/tests/curve.rs:319` |
| NURBS | Curve derivatives (NurbsCurve, impl Curve) and p-curves (NurbsCurve2) | 25 | verified | `crates/nurbs/tests/derivatives.rs:170` |
| NURBS | Knot insertion, splitting and restriction of curves | 26 | verified | `crates/nurbs/tests/insert_knot.rs:60` |
| NURBS | Knot removal within a bound | P4-3 | verified | `crates/nurbs/tests/remove_knot/main.rs:1` |
| NURBS | Joining curves end to start | P4-2 | verified | `crates/nurbs/tests/join.rs:58` |
| NURBS | NURBS surfaces: construction, evaluation, partial derivatives, normal | 27 | verified | `crates/nurbs/tests/surface/partials.rs:59` |
| NURBS | Surface knot insertion and constant-u/v curves | 28 | verified | `crates/nurbs/tests/surface_operations.rs:192` |
| NURBS | Surface splitting at a parameter and at creases | 21, 28 | unchecked | `crates/nurbs/tests/surface_split.rs:40` |
| NURBS | Measuring G2/G1 mismatch across a surface boundary | 29 | verified | `crates/nurbs/tests/curvature_boundary.rs:1` |
| Fitting | Interpolation through points | 30, 31 | verified | `crates/fit/tests/interpolation.rs:220` |
| Fitting | Least-squares curves, solver, rank and Schoenberg-Whitney checks | 30, 31 | verified | `crates/fit/tests/least_squares.rs:114` |
| Fitting | Curve approximation to a tolerance | 32 | verified | `crates/fit/tests/approximation.rs:96` |
| Fitting | Bound on a fitted curve between its data points | 32 | verified | `crates/fit/tests/sag_bound.rs:35` |
| Fitting | Several curves on shared knots, for lofts | 32 | unchecked | `crates/fit/tests/shared_knots.rs:197` |
| Fitting | Surface least squares and approximation to a tolerance | 33 | verified | `crates/fit/tests/grid_surface.rs:110` |
| Fitting | Hard-input corpus: uneven spacing, near-duplicates, near-cusps | 33 | broken | `crates/fit/tests/corpus_hard_inputs.rs:58` |
| Construction | Surfaces from curves: extrude (line→plane, circle→cylinder, spline→spline) | P4-7 | verified | `crates/construct/tests/line.rs:146` |
| Construction | Surfaces of revolution (line → cylinder/plane/cone, circle → torus/sphere spline, spline profile) | P4-8; P4-27 (open) | partial | `crates/construct/tests/revolve_line.rs:711` |
| Construction | Planar profiles (plane finding, creases, holes, orientation, area) | P4-9 | verified | `crates/construct/tests/profile_area.rs:119` |
| Construction | Lofts: compatible sections, ruled surfaces, lining up and splitting sections, lofted surfaces, sharp sections and point ends, end tangent/curvature | P4-10 to P4-15 | verified | `crates/construct/tests/loft.rs:255` |
| Construction | Path frames and swept surfaces to a tolerance | P4-16, P4-17 | verified | `crates/construct/tests/path_frames.rs:211` |
| Construction | Hole operator (genus operator: kill_face_make_handle and make_face_kill_handle) | P4-20 | verified | `crates/topology/tests/genus.rs:562` |
| Construction | Collapsed-side marker (apex and pole sides) and its use in checks and records | P4-18, P4-19 (open) | missing | `docs/plan.md:1603` |
| Construction | Extruded, revolved, lofted, ruled and swept BODIES (solids and shells from profiles) | P4-21 to P4-33 (open) | missing | `docs/plan.md:1667` |
| STEP read | Part 21 reading (header, data section, values, comments, positions, limits) | 36 | unchecked | `crates/step/tests/reader.rs:1` |
| STEP read | Import of analytic bodies (planes, cylinders, lines, circles; solids with a hole; seams; tolerances) | 37; T3 (open) | unchecked | `crates/step/tests/import.rs:1` |
| STEP read | Open shells (sheets) with boundary edges | B5 | verified | `crates/step/tests/import_open.rs:1` |
| STEP read | Units (length SI prefixes, converted units such as the inch, plane angle) | X2 | verified | `crates/step/tests/import_units.rs:221` |
| STEP read | Several pieces in one file (several solids or sheets read as one body with several shells) | V2 | unchecked | `crates/step/tests/several_pieces.rs:1` |
| STEP read | Spline edge curves in import (B-spline and rational B-spline, on planes) | S5, S6, S7 (open) | partial | `crates/step/tests/import_spline_curves.rs:1` |
| STEP write | Export of analytic bodies (planes, cylinders, lines, circles; solids and sheets) | 34, 35 | unchecked | `crates/step/tests/export.rs` |
| STEP write | Open shells by kind and free edges (OPEN_SHELL under SHELL_BASED_SURFACE_MODEL, closed shells, solids with free edges) | B6 | unchecked | `crates/step/tests/export_by_kind.rs:149` |
| STEP write | Spline export (B_SPLINE_CURVE/SURFACE_WITH_KNOTS, rational forms, PR #259) | S4 | unchecked | `crates/step/tests/export_splines.rs:387` |
| STEP write | Units on export (length unit and uncertainty in the file context) | 34 | unchecked | `crates/step/tests/context.rs:37` |
| STEP write | Several pieces (several MANIFOLD_SOLID_BREPs or surface models, bodies with several shells) | V2 | unchecked | `crates/step/tests/several_pieces.rs:131` |
| STEP write | Torus export (refused by name for now) | G10 (open) | missing | `crates/step/tests/export_unsupported_torus.rs:43` |
| Booleans | Boolean contract types: Operation, BooleanOptions, BooleanError, BooleanResult (kernel) | P5-2 | unchecked | `crates/kernel/src/boolean.rs:19` |
| Booleans | Union, intersection and subtraction of two solids | P5-19 to P5-43, P5-72 (open) | missing | `crates/kernel/src/lib.rs` |
| Booleans | Boolean building blocks in other crates: part of a curve, split an edge, two bodies in one, sew/cut edges | P5-3, P5-5 to P5-7; P5-6a (open) | unchecked | `crates/topology/src/split.rs` |
| Booleans | intersect crate: surface-surface intersection result types and result checker | P5-11; P5-12 to P5-17 (open) | partial | `crates/intersect/src/lib.rs:9` |
| Booleans | Nearest point on analytic shapes (Line, Circle, Ellipse, Plane, Cylinder) | P5-4 | verified | `crates/geometry/tests/nearest_point.rs:83` |
| Booleans | Measure of a body and membership oracles in test support (volume, area, solid angle, cells) | P5-9, P5-10 | verified | `crates/test-bodies/tests/integrals.rs:64` |
| Booleans | Change report (kernel crate): record of what an operation did, checker, and join of two steps | P6-1 | unchecked | `crates/kernel/src/report.rs` |
| Feature tree | Feature tree and history | Phase 6 | missing | no code in `crates/` |
| Tessellation | Meshes from bodies | Phase 7 | missing | no code in `crates/` |

## Known gaps

The largest gaps, by area. Smaller limits, each with its options, are in
[enhancements.md](enhancements.md).

- **Booleans.** No union, intersection or subtraction yet: the contract types,
  the building blocks and the test measure exist, but nothing intersects two
  surfaces (P5-12 to P5-17) and no boolean is assembled (P5-19 onwards).
- **Construction.** Surfaces from curves work, but no extruded, revolved,
  lofted or swept body is built (P4-21 to P4-33), and a cone's apex or a
  sphere's pole cannot be part of a body until the collapsed-side marker
  lands (P4-18, P4-19).
- **STEP.** No outside reader has opened rcad's files ("Checking against a
  real reader" in enhancements.md). Cones, ellipses, spheres and tori are not
  read or written (G9, G10, G11); spline surfaces are not read (S6); voids and
  a tolerance per entity are not carried (V1, T3).
- **Validation.** Nothing checks that a solid's faces point outward, so a box
  with every face reversed passes `validate()` (S9). Self-crossing loops are
  not detected, and the geometric check samples rather than proves.
- **Saving and loading.** Loading checks structure but not winding ("Checking
  loaded records in full"). Every JSON fixture comes from rcad's own writer.
- **Area and volume.** Measured on planes and cylinders only; no cone, sphere,
  torus or spline face is checked.
- **Fitting.** The hard-input corpus records overshoot and poor fits on very
  uneven, near-duplicate and near-cusp data.
- **Feature tree and tessellation.** Phases 6 and 7 are not started.
