# Plan

Task queue. Pick the next unchecked task whose dependencies are all checked.
At most three open PRs at once.

Every task is sized for a **20-30 minute review**. If a task grows past that
while working on it, split it and open two PRs rather than one large one.
Review throughput is the binding constraint on this project — a task that
can't be reviewed properly is worse than a task not done.

Implement from `docs/design.md` and the papers it cites. Do not copy code
or comments from other CAD kernels. Their design *rationale* is fair game
and often valuable — restate it in your own words in `docs/decisions.md`
with attribution when it informs a choice here.

---

## Phase 1 — scaffolding, primitives, structure

- [x] **1. Cargo workspace and CI.**
  Workspace with `numeric`, `geometry`, `topology` crate stubs (empty,
  compiling). CI runs `cargo fmt --check`, `cargo clippy -- -D warnings`,
  and `cargo test` on every push. Add `cargo-deny` with an allowlist of
  permissive licences only (MIT, Apache-2.0, BSD, ISC, Unicode) so a
  copyleft dependency fails the build.
  _Depends on: nothing._

- [x] **2. `numeric`: `Tolerance`.**
  Per-entity tolerance value (not a global constant — see design doc,
  Tolerance model). Defaults: `1e-5` mm linear, `1e-11` rad angular.
  Comparison helpers (`is_zero`, `eq_within`, `is_parallel`). Phase 1 backs
  these with plain `f64` comparisons; call sites must not care.
  Document the dynamic range and the 100x guard band in rustdoc.
  _Depends on: 1._

- [x] **3. `geometry`: `Curve` and `Surface` traits.**
  Trait signatures only, no implementors. Must include
  `derivatives(u, order)` / `derivatives(u, v, order)` supporting at least
  order 2, plus `evaluate`, `normal` (surfaces), parameter domain, and
  bounding box. Getting derivative order right here is the whole point of
  doing traits before implementors.
  _Depends on: 1._

- [x] **4. `geometry`: `Line` and `Plane`.**
  First trait implementors. Unit tests for evaluation, derivatives, normals,
  bounding boxes, and behaviour outside the parameter domain.
  _Depends on: 2, 3._

- [x] **5. `geometry`: `Circle`/`Arc` and `Cylinder`.**
  The curved primitives. Cylinder introduces a **seam** (parameter space
  wraps in u) — decide and document in the PR whether seams are represented
  explicitly (OpenCascade-style) or avoided (ACIS-style). This decision
  outlives the task, so record it in `docs/decisions.md`.
  _Depends on: 4._

- [x] **6. `topology`: arena storage and halfedge types.**
  Generational-index arenas (one per entity type) for `Vertex`, `HalfEdge`,
  `Edge`, `Loop`, `Face`, `Shell`. Two decisions to make explicitly and
  record in `docs/decisions.md`: whether `Edge` is a distinct arena type or
  folded into `HalfEdge.twin`, and whether p-curves live on `HalfEdge`
  directly or in a side table. No operations yet — structure only.
  _Depends on: 1._

- [x] **6a. `geometry`, `topology`: 2D curves for p-curves.**
  A curve type in a surface's (u, v) parameter space, which `Curve` cannot
  express because it is 3D only. 2D point and vector types, a trait with
  domain, evaluation and derivatives to at least order 2, and line and
  circle implementors: enough for every edge of the box and the cylinder
  (tasks 12 and 13). Decide whether a p-curve must share its 3D edge curve's
  parameterization, and record it in `docs/decisions.md`. Attach p-curves to
  halfedges where task 6 decided they live. Tests check that p-curves mapped
  through `Plane` and `Cylinder` land on the matching 3D curves within
  tolerance, including both sides of the seam.
  _Depends on: 5, 6._

- [x] **7. `topology`: stable IDs.**
  Persistent IDs assigned at creation, never reused or renumbered, mapped
  to and from arena handles. Separate from generational indices — see
  design doc, Storage and identity. Small task, but it must land before
  anything starts handing out references to geometry.
  _Depends on: 6._

- [x] **8. `topology`: Euler operators, part 1.**
  `MVFS` (make vertex-face-shell) and `MEV` (make edge-vertex), plus their
  inverses. These are the minimum needed to begin building anything. Unit
  tests assert the Euler-Poincaré invariant holds after every operation.
  _Depends on: 6, 7._

- [x] **9. `topology`: Euler operators, part 2.**
  `MEF` (make edge-face) and `KEMH` (kill edge, make hole), plus inverses.
  Completes the set needed for closed solids with holes.
  _Depends on: 8._

- [x] **10. `topology`: `validate()`.**
  Euler-Poincaré check, twin reciprocity, loop closure, consistent winding,
  no dangling handles, and **transitivity of coincidence** (see design doc
  — if A≈B and B≈C but A≉C, the body is invalid). Tests use hand-built
  valid and invalid structures, including a deliberately non-transitive one.
  _Depends on: 2, 9._

**11. Serialization round-trip.**
`serde` JSON for topology + geometry. Debug/test format only — no
stability guarantee, documented as such so it doesn't accrete
compatibility obligations. Split in two to keep each review small:

- [x] **11a. Geometry records.**
  A record per curve and surface kind that saves its constructor inputs and
  rebuilds through the constructor. JSON round-trip tests.
  _Depends on: 4._

- [x] **11b. Body records.**
  Save and load a body by stable ID, using 11a for its geometry. Round-trip
  tests: build → serialize → deserialize → `validate()` → compare.
  _Depends on: 10, 11a._

- [x] **12. Construct a box.**
  Build a box (8 vertices, 12 edges, 6 faces) purely through Euler
  operators — no direct handle manipulation. `validate()` it, round-trip it
  through JSON. First end-to-end proof the stack composes.
  _Depends on: 11b._

- [x] **13. Construct a cylinder.**
  Same, but exercising curved geometry: two planar caps, one cylindrical
  lateral face, circular edges, and the seam from task 5. This is the task
  that actually tests whether the `Surface` trait boundary holds up.
  _Depends on: 5, 12._

**14. Near-degenerate test corpus.** Split in two, because phase 1 had no
orientation predicate for the corpus to exercise:

- [x] **14a. `numeric`: `f64` orientation predicates.**
  `orient2d` and `orient3d` over plain `f64`, as the crate layout in the
  design doc describes for phase 1, with the signature phase 2 keeps.
  _Depends on: 13._

- [x] **14b. The corpus.**
  Near-collinear, near-coplanar, and near-coincident inputs, recorded as
  tests with their current (phase 1, `f64`) behaviour documented — including
  the cases that fail. This is the regression target phase 2 has to fix, so
  it must exist before phase 2 starts rather than being written to match
  whatever phase 2 produces.
  _Depends on: 14a._

---

## How phases 2 and 3 run

At the owner's direction, for the alpha push:

- **In parallel.** A task can start as soon as every task it depends on is
  merged into the development branch with CI passing. Independent tasks run
  at the same time, each in its own worktree and PR. The three-open-PR limit
  still applies.
- **Bundled.** Closely related tasks may go in one PR, as listed below. A
  bundle checks each of its tasks' boxes.
- **Broken on purpose.** After a bundle merges, a breaker pass attacks it
  before anything that depends on it starts. The breaker works like a manual
  QA tester trying to break the kernel through its public API:
  - hostile and malformed input: NaN, infinities, subnormals, `f64::MAX`;
  - empty, duplicate and coincident data;
  - extreme scales, and values exactly at every documented threshold;
  - degenerate geometry;
  - long random sequences;
  - records edited by hand;
  - using the API in orders it doesn't expect.
  It reports only what it can reproduce. Each finding becomes a fix with a
  test, or a recorded limit, before dependent work starts. (This is about
  kernel correctness, not security.)

Bundles and the order they can start in. Bundles in the same wave can run in
parallel:

| Wave | Bundles | Needs |
|---|---|---|
| 1 | Phase 2: 15. Phase 3: 21 + 22, 23 (owner input), then 23a | Phase 1 |
| 2 | Phase 2: 16, then 17 + 18. Phase 3: 24 | 15; 21 |
| 3 | Phase 2: 19, 20. Phase 3: 25 + 26, and 30 | 16, 18; 22, 24 |
| 4 | Phase 3: 27 + 29, and 31 | 25; 25, 30 |
| 5 | Phase 3: 28, and 32 | 23a, 26, 27; 31 |
| 6 | Phase 3: 33 | 27, 32 |

Phase 3's waves can run alongside phase 2's only if the owner allows phase 3
to start early. The owner allowed it, and the STEP track, on 2026-12-12.

The STEP track (34–37) needs only phase 1, so it can run alongside both once
the owner allows it: 34, then 35 and 36 in parallel, then 37. A breaker pass
follows 36 and 37, aimed at the parser with malformed files.

---

## Phase 2 — exact arithmetic

Expanded at the end of phase 1 from design.md and what phase 1 found:

- Nothing in the kernel calls `orient2d` or `orient3d` yet.
- `Tolerance`'s helpers are handed values already computed in `f64`, such as
  a length or an angle. Swapping their internals cannot make those exact,
  because exactness needs the coordinates the value came from.
- The corpus in task 14b asserts phase 1's answers. So each exact predicate
  must land in the same PR as the corpus update it causes.

Coincidence, unlike orientation, is a distance against a tolerance. It can be
decided exactly from the coordinates, but it stays non-transitive, so
`validate()` still has to check transitivity.

- [x] **15. Settle phase 2's scope in design.md.** _Decision; docs only._
  design.md says phase 2 changes only the comparisons behind `Tolerance` and
  `validate()`, with no call-site changes. It also says no `f64` epsilon
  comparison that decides topology survives phase 2. Given the findings
  above, both cannot hold. Propose wording that says:
  - orientation signs and vertex coincidence become exact, computed from
    coordinates;
  - extent, parallelism and full-turn checks stay tolerant `f64` comparisons,
    as tolerant modeling of geometry.
  The decision entry records the rejected alternative: `Tolerance` as the only
  seam. design.md is protected, so the wording needs approval before the PR.
  _Depends on: 14b._

- [x] **16. `numeric`: exact orientation predicates.** _Decision._
  Make `orient2d` and `orient3d` exact. Choose between:
  - the `robust` crate (MIT OR Apache-2.0, a port of Shewchuk's adaptive
    predicates), which design.md names; and
  - our own implementation from Shewchuk's paper, given the near-dependency-free
    rule.
  Record the one rejected. Keep the signature; `None` remains only for
  non-finite input. Keep the tests at every scale from task 14a.
  In the same PR, update `crates/numeric/tests/degenerate.rs`: every recorded
  phase 1 answer becomes the exact one, and any that doesn't is a finding to
  document, not a test to adjust. (`incircle`/`insphere` belong with
  tessellation, not here.)
  _Depends on: 15._

- [x] **17. `numeric`: exact coincidence.**
  A predicate that decides from coordinates, exactly, whether two points are
  closer than the linear tolerance: the sum of squared differences against
  the tolerance squared, without rounding. It is strict `<`, as now. `numeric`
  does not know `Point3`, so it takes coordinates. Test at the tolerance,
  one ulp either side, and across the model range, using the exact checker in
  `crates/topology/tests/degenerate.rs` as the oracle. If task 16 builds its
  own expansion arithmetic, reuse it.
  _Depends on: 15._

- [x] **18. Use exact coincidence in `validate()` and `Line::between`.**
  Both decide whether two points coincide, and they must agree. In the same
  PR, update `crates/topology/tests/degenerate.rs` to the exact answers. The
  3-4-5 body, recorded as wrongly rejected, should now validate. The
  transitivity check stays.
  _Depends on: 17._

- [x] **19. Audit the remaining `f64` comparisons.**
  List every comparison in `geometry` and `topology` that decides something,
  and record in decisions.md which side of task 15's line each falls on:
  exact predicate, or tolerant modeling and why. Fix any that should have
  moved. Docs plus small fixes; if a fix is large, split it out as its own
  task.
  _Depends on: 16, 18._

- [x] **20. Check loop winding in `validate()`.** _Decision._
  design.md says `validate()` checks consistent winding. It only checks that
  an edge's two sides run opposite ways (a deviation flagged in PR #48). This
  task is the kernel's first caller of an exact orientation predicate. Outer
  loops should run counter-clockwise about the face's outward normal, and
  holes clockwise, judged in the face's (u, v) space.
  - **Decision first:** how a face knows its outward side. Either the
    surface's normal always points out of the solid, as the box and cylinder
    tests build it, or a face carries a sense flag, as Parasolid's do. Record
    the rejected one.
  - **Split** if checking curved p-curves (`Circle2`) makes it more than one
    review.
  _Depends on: 16._

Not phase 2, noted so they aren't lost:
- KFMRH, the Euler operator that makes a through-hole, belongs with the first
  construction that needs a genus above zero.
- Checking that p-curves match their 3D curves within tolerance is tolerant
  modeling, not exact arithmetic.
- Simulation of Simplicity waits for intersection curves, as design.md says.

---

## Phase 3 — NURBS and fitting

Decomposed at the end of phase 1, at the owner's request, from
[drafts/phase-3.md](drafts/phase-3.md) and eight research reports. Two notes
on that:
- This is earlier than the rule below allows, so re-check sizes and
  dependencies against the code once phase 2 is done.
- For the push to a working alpha, the owner has waived the 20-30 minute
  review limit for now. These tasks are larger than phase 1's: each is still
  one coherent change with its own tests.

Every task names an oracle that shares no code with the implementation. Papers
and books cited by the research were recalled from memory, not opened, so check
each against the text before it is cited in decisions.md.

Neither `nurbs` nor `fit` depends on `topology` or on phase 2. The owner
allowed phase 3 to start before phase 2 finishes (2026-12-12).

### Groundwork in `geometry`

- [x] **21. Breaks and undefined normals.** _Decision._
  - **Breaks.** Shapes are continuous, but splines may have breaks in a
    derivative at knots. Add default trait methods for:
    - derivatives from a chosen side;
    - listing parameters where a shape is not twice differentiable.
  - **Undefined normals.** One shared rule for when a surface normal is
    undefined rather than poorly conditioned. Research showed that the angle
    between `S_u` and `S_v` is useless for this: it stays 90° all the way into
    a sphere's pole. So the rule is a magnitude test,
    `|S_u × S_v| ≤ (tol / L) · max|S_u| · max|S_v|` over the face. On a 1 m
    sphere it marks the pole region at `sin v ≤ 1e-8` and not at `1e-6`.
  - **Curve tangents.** Where the derivative passes through zero, use
    one-sided limits rather than reporting a missing tangent.
  - Record the rejected alternative: an angle-based test.
  _Depends on: phase 1._

- [x] **22. Shared shape checks that work for splines.**
  The contract checks use a fixed finite-difference step (`1e-5`) and limit
  (`1e-6`), which fail a correct spline at a knot where `C'''` jumps.
  - Scale the step and the limit to the shape.
  - Check each smooth piece separately, using task 21's break list.
  - Move the checks to an unpublished test-support crate, so `nurbs` can use
    them.
  This changes existing tests: log it in test-changes.md and flag it.
  _Depends on: 21._

- [x] **23. Where NURBS records live.** _Decision; owner input._
  Records are a closed enum per trait in `geometry` (PR #33). A downstream
  `nurbs` crate can't add a variant. The options:
  - put the NURBS types in `geometry`, as a module rather than a crate;
  - move the record enums to a crate above both;
  - reopen PR #33's rejected open registry.
  Expensive to reverse: saved data depends on it.
  **Decided by the owner:** move the record enums to a crate above both, and
  make `nurbs` a crate. design.md's crate layout gives the reasons and the
  rejected options. Task 23a does the move.
  _Depends on: phase 1._

- [x] **23a. Move records to a `records` crate.** _Decision._
  - New crate `records`, over `geometry`, holding `CurveRecord`,
    `SurfaceRecord`, `Curve2Record`, `RangeRecord` and `FrameRecord`, their
    `build`, and the `serde` feature.
  - Replace each shape trait's `record()` with `as_any()`. `records` turns a
    `&dyn Curve` and the like into a record by downcasting to the types it
    knows. Shapes it doesn't know have no record, as now.
  - `topology` saves and loads through `records`.
  - **Oracle:** the JSON fixtures in `crates/topology/examples/data/` and the
    record round-trip tests must pass with the bytes unchanged. Moved tests
    are logged in test-changes.md.
  - **Decision:** downcasting rather than a visitor trait. Record the
    rejected one.
  - Before task 28, so NURBS records are added to `records` from the start.
  _Depends on: 23._

### `nurbs`: curves

- [x] **24. Knot vectors, curves and evaluation.** _Decisions._
  - **Crate and `KnotVector`:** validation, span lookup, multiplicity.
  - **`NurbsCurve`:** construction, and de Boor evaluation of a point.
  - **Basis-function values,** which fitting needs.
  - **Decisions,** each recorded with the rejected alternative:
    - control points and weights stored as a pair, not pre-multiplied;
    - weights strictly positive; a negative weight takes a curve outside its
      control points, which breaks bounding boxes;
    - knots a flat list, compared exactly, never rescaled (a p-curve shares
      its edge's parameter), with interior multiplicity at most the degree;
    - clamped ends only, with other forms converted on input;
    - degree at most 25, as OpenCascade allows;
    - a bound on knot magnitude, since `MAX_ANGLE` covers angles only.
  - **Oracles:**
    - polynomials in closed form;
    - the exact rational arc in drafts/phase-3.md. Its control points are
      `(1,0)`, `(1, tan φ/2)`, `(cos φ, sin φ)` with weights `1, cos φ/2, 1`;
      state them in the test.
    - Basis functions sum to 1, and agree with de Boor.
    - Each span lookup is tested at, just below and just above every knot.
  _Depends on: 21._

- [x] **25. Curve derivatives, `impl Curve`, and `NurbsCurve2`.**
  - **Rational derivatives** by the quotient-rule recurrence, to the existing
    cap of 16. Research measured order-2 errors of about 1e-13 or better with
    weight ratios up to 1:1e4, and orders up to 16 stay near 1e-15 on the
    arc. So no degree-based cap: rational derivatives never vanish.
  - **`NurbsCurve2` for p-curves:** a separate public type over a private
    shared core. Rejected: one generic public type, which would let a
    parameter-space curve pass for a model-space one.
  - **Oracles:** the closed-form arc derivatives to order 16, and the shared
    checks from task 22.
  _Depends on: 22, 24._

- [ ] **26. Knot insertion, splitting and restriction.**
  - Insert knots, with shape and derivatives unchanged.
  - Split a curve, and restrict it to a sub-range by inserting knots:
    trimming never adds a separate domain field.
  - Convert unclamped input to clamped.
  - **Oracle:** the pieces match the original at equal parameters.
  _Depends on: 25._

### `nurbs`: surfaces

- [ ] **27. Surfaces: construction, evaluation, derivatives, normal.**
  - `NurbsSurface` with separate degrees and knots in u and v, and
    non-square control nets.
  - Partial derivatives to the cap.
  - The normal under task 21's rule, and `impl Surface`.
  - **Oracles:**
    - the product of two exact arcs, a rational biquadratic patch of a sphere
      whose partials are products of closed forms;
    - on that sphere, `S·S_u = 0` and `S_u·S_u + S·S_uu = 0`;
    - a collapsed side, at the pole;
    - the shared checks.
  _Depends on: 25._

- [ ] **28. Surface operations and records.**
  - Curves at constant u or v.
  - Surface knot insertion.
  - Records and JSON for curves, p-curves and surfaces, as task 23 decides.
  - **Oracles:**
    - an isoparametric curve equals the surface along its line;
    - shape is unchanged by insertion;
    - knots, points and weights come back bit for bit.
  _Depends on: 23a, 26, 27._

- [ ] **29. Measuring G2 across a boundary.**
  The sampled maximum mismatch in normal curvature between two surfaces along
  a shared boundary, from one-sided second derivatives. Phase 4's lofts need
  it to prove G2.
  - **Oracles:** two halves of one sphere match; a sphere against a cylinder
    of the same radius mismatches by a known amount.
  _Depends on: 27._

### `fit`

- [x] **30. Crate, parameters and solver.** _Decisions._
  - **`FitTolerance`,** its own type. Rejected: reusing `Tolerance`, since fit
    error and coincidence are different concerns.
  - **Parameterization:** a caller-chosen exponent `a` in `[0, 1]`, with
    presets uniform (0), centripetal (½) and chord length (1). Default:
    centripetal. In research on uneven spacing, chord length overshot the
    data's extent by 424% and centripetal by 6%.
  - **Banded least squares by Givens QR.** Rejected: normal equations. On
    nearly singular data they gave 27% coefficient error without any flag;
    QR gave about 1e-8.
  - **Rank check:** `min|Rᵢᵢ| / max|Rᵢᵢ|`, an error below `1e-12`. Test just
    above and below it, on matrices with known singular values.
  - **Schoenberg-Whitney check,** by greedy earliest match, reporting the
    failing basis function. Research found that "every span has data" is
    neither necessary nor sufficient, while the greedy check matched a rank
    test in every case.
  _Depends on: 24._

- [ ] **31. Curves through and near points.**
  - A least-squares curve for given knots and parameters, in 2D and 3D.
  - Interpolation.
  - Prescribed end derivatives as vector constraints, reusable on control-point
    rows for lofts.
  - **Oracles:**
    - a known spline is recovered from its own samples;
    - interpolation passes through every point;
    - end tangents and curvatures are exact.
  _Depends on: 25, 30._

- [ ] **32. Curve approximation to a tolerance, and shared knots.** _Decision._
  - **Approximation:** insert a knot at the worst residual and solve again.
    Stop at:
    - the tolerance (success);
    - a knot budget;
    - when progress stalls;
    - or a Schoenberg-Whitney failure.
    A tolerance not met is an error, not a flag.
  - **The error claim:** exact at data points, with a Bézier flatness bound
    between them. Rejected: Dierckx's smoothing factor, a sum-of-squares
    budget that can't promise a maximum error.
  - **Several curves on shared knots,** for lofts.
  - **Oracle:** the error is checked densely between points, in tests only.
  _Depends on: 31._

- [ ] **33. Surfaces from point grids, and the hard-input corpus.**
  - A least-squares surface for given knots.
  - Surface approximation to a tolerance.
  - A corpus of hard inputs: uneven spacing, near-duplicates, near-cusps.
    Each is recorded with its current answer, as in task 14b.
  - **Oracle:** a known surface is recovered from its own samples.
  _Depends on: 27, 32._

### Deferred, with reasons
- **To phase 4.** Degree elevation, knot removal, reversal, making loft
  sections compatible, exact `Line`/`Circle` to NURBS, and corresponding
  points across sections. Fitting takes its degree from the caller, so only
  lofts need elevation. Research recommends elevation by Bézier
  decomposition, then knot removal, which is easiest to review now that ends
  are clamped.
- **To phase 4, as owner decisions:**
  - how a collapsed boundary is represented (drafts/phase-3.md Q2);
  - whether faces are always split at creases (Q4).
- **To phase 5.** Fitting a p-curve at its edge's parameter.

---

## STEP track — AP242 export and import of analytic bodies

Runs alongside phases 2 and 3; see design.md's STEP section. Covers bodies
made of lines, circles, planes and cylinders. Splines come after phase 3.

- [x] **34. `step` crate and Part 21 writer.** _Decisions._
  A Part 21 writer: header, data section, instance numbers, and the encoding
  of strings, reals, enumerations, lists and unset values. Writes the AP242
  header and the product, unit and uncertainty context, with no body yet.
  Tests: escaping, reals that read back bit-for-bit, the header for a known
  input.
  - **Decision:** the exact AP242 Edition 4 schema name, taken from the
    standard. Record where it came from.
  - **Decision:** which uncertainty to write when a body's entities carry
    different tolerances. Record the rejected one.
  _Depends on: phase 1._
- [x] **35. Export analytic bodies.** _Decision._
  Write a body using design.md's mapping. Golden `.stp` files for the sheet,
  box and cylinder in the corpus, and an `examples/to_step`. Tests: each
  halfedge's orientation and each face's sense; an open shell; a lone-vertex
  loop; a body with a hole.
  - **Decision:** whether stable IDs travel in entity names. Record the
    rejected one.
  - Face sense follows task 20's rule. If this lands first it relies on the
    box and cylinder builders making normals point out, and task 20 updates
    it if it picks a flag.
  _Depends on: 34._
- [x] **36. Part 21 reader.**
  Parse a Part 21 file into untyped instances: header, instance numbers,
  references, every value kind, comments. No AP242 meaning yet. Errors give a
  line and column, never panic. Tests: a malformed-input corpus (truncated,
  unbalanced, bad escapes, dangling and duplicate references, huge numbers);
  reading 35's golden files back.
  _Depends on: 34._
- [x] **37. Import analytic bodies.** _Decision._
  Build a body from the entities 35 writes, computing p-curves in closed form
  on planes and cylinders. Check with `validate()` at the import tolerance.
  Unsupported entities fail by name and instance number. Tests: round-trip of
  every golden file to an equal body; each unsupported entity; gaps exactly
  at, under and over the import tolerance.
  - **Decision:** the import tolerance's value and how it is stored on
    imported entities. Record the rejected one.
  _Depends on: 35, 36._

After phase 3, not yet tasks: B-spline curves and surfaces on export and
import, with fitted p-curves (pulled forward from phase 5); spheres, cones
and tori once those surfaces exist; a corpus of real files from other
systems, licence checked before any file enters the repository. Checking our
files with an outside STEP tool in CI would change the workflows, so it needs
the owner's approval first.

---

## Shared tracks — before and alongside phase 4

Work that phase 4, and later phase 5, build on. design.md has the rules:
Tolerance model, Topology representation, Topology construction, Geometry layer
and STEP. These tasks run beside phase 3's. Each has to finish before the first
task that names it, not before phase 4 as a whole.

- **Labels.** These tasks keep the labels of their drafts (B1, T1, S3), instead of
  continuing the numbers, so that a task and its draft can be compared. `P4-*` and
  `P5-*` are the tasks of [drafts/phase-4.md](drafts/phase-4.md) and
  [drafts/phase-5.md](drafts/phase-5.md), and labels not found here are in
  [drafts/tracks.md](drafts/tracks.md). A draft's task isn't in the queue until it
  is in this file. Where a draft and this file differ, this file holds.
- **Order.** 23a is done, so B1 is next in `topology`: B1 to B4, then T1, T2 and S3
  run one after the other, because they change the same files. S0, S2, G3, G5 and
  X2 can start at any time, and P6-1 follows S0. S7 follows task 32.
- **Left in the drafts for now:** rigid moves (G1, G2), tolerance in STEP files
  (T3), the winding of mixed loops and which side is out (S8, S9), several shells,
  more STEP formats, import repair, mass properties and queries. Phase 4 doesn't
  wait for them.

### B. Free halfedges and body kind

Today every edge has two halfedges and each belongs to a face, so a surface with a
boundary edge can't be stored. Open surfaces are built as two-sided sheets, and
STEP export guesses (`is_sheet` in `crates/step/src/shapes.rs`) that a shell is
open when all its faces lie on one plane or one cylinder. design.md has the count
with boundaries, where `B` is the number of boundary cycles.

- [ ] **B1. A halfedge may have no face.** _Decision._
  - `HalfEdge` stores one value: either "on a face", with its loop and
    p-curve, or "free". `parent_loop()` and `pcurve()` return `Option`.
  - No behaviour changes: nothing can make a free halfedge yet. This PR is the
    type change and its callers, so that B2 is only about the rules.
  - **Decision:** one enum. Rejected:
    - two separate `Option`s, which could disagree;
    - no twin on a boundary edge, which breaks `twin()` for every caller;
    - a loop with no face round the hole, which makes `Loop::face` optional
      and creates and destroys a loop ID whenever a boundary splits or joins.
  - **Oracle:** every existing test passes with only accessor calls changed,
    and the JSON and `.stp` fixtures are byte for byte the same. Log the test
    changes in test-changes.md.
  - Breaking change to `topology`'s public API; flag it.
  _Depends on: 23a (to avoid a conflict, not for anything in it)._

- [ ] **B2. Free halfedges in records and `validate_structure()`.**
  - **Records:** `HalfEdgeRecord`'s loop and p-curve become optional and are
    left out when absent, so existing JSON is unchanged. One without the other
    is a load error.
  - **Rules**, each with its own fault naming the entity:
    - following `next` from a free halfedge stays on free halfedges and closes;
    - a free halfedge's twin is on a face (two free halfedges would be a wire);
    - at most one free halfedge starts at a vertex. Two mean that two sheets
      touch at a point, which is non-manifold;
    - the count above.
  - **Oracles,** all hand-written records with counts worked out by hand: a
    square (`B=1`), an annulus of two faces (`B=2`), a tube with both ends
    open (`B=2`), a box with one face missing (`B=1`), and a Möbius strip,
    which must be refused because its halfedges can't be paired in opposite
    directions.
  - **Boundaries:** zero, one and two free halfedges at a vertex: zero and one
    pass, two fail.
  _Depends on: B1._

- [ ] **B3. Operators that remove and add a face at a boundary.** _Decision._
  - `remove_face`: the face goes, and its outer loop becomes a boundary cycle.
    `F−1, L−1, B+1`.
  - `cap_boundary`: the inverse. It takes the new face's geometry and one
    p-curve per halfedge, in order.
  - Refused, with a typed error and the body unchanged:
    - a face with inner loops or a lone-vertex loop;
    - the only face of a shell;
    - on its own, a face beside an edge that is already free, or with both
      sides of one edge (a seam): the edge would be left as a wire;
    - a face whose removal leaves a vertex with two free halfedges.
  - **What phase 5 will meet.** Dropping a group of faces one at a time hits
    the last three refusals: each inner edge of the group becomes free on both
    sides, and the last face has no neighbour. So there is a third operator,
    `remove_faces`, which takes a set of faces, removes them with the edges and
    vertices used by nothing else, and frees the rest. It handles faces with
    holes and may remove a whole shell. If what is left falls apart, each
    connected part becomes its own shell. The single-face form is the case of
    one face. If the review is too long, the set is a second PR, before phase
    5 tries it.
  - The existing operators refuse a corner or halfedge on a boundary by name.
    Adding faces outward from a boundary is not needed by any task yet.
  - **Decision:** a pair that removes and adds one face. Rejected: creating
    free edges one at a time, which passes through states that fail
    `validate_structure()`.
  - **Oracles:** counts by hand for a box losing one, then an opposite, face,
    then two neighbours and their shared edge together; a cylinder losing its
    side face, which takes its seam with it and leaves two shells; remove then
    cap gives back the same structure up to new face and loop IDs;
    the random operator chains in `tests/euler.rs` gain both operators, with
    the count checked in the test rather than by `validate()`.
  _Depends on: B2._

- [ ] **B4. Body kind.** _Decisions._
  - `BodyKind { Solid, Sheet }`, non-exhaustive, on `Body`. A new body is a
    solid; `Body::set_kind` changes it. In records, left out for a solid, so
    existing JSON is unchanged and old bodies load as solids.
  - `validate()` reports a solid with a free edge and names the edge.
    `validate_structure()` doesn't, so a solid can be built face by face.
  - A sheet's outward side is its front, as `same_sense` gives it.
  - **Decision:** the kind is stated, and the boundary is computed; neither
    is inferred from the other. Rejected: inferring the kind from free edges,
    which turns a solid with a gap into a sheet without a word.
  - **Decision:** a sheet with no free edge is allowed.
  - **Oracle:** the truth table kind × boundary, on the hand-written records
    of B2. One free edge is the boundary case: a solid fails with exactly one.
  _Depends on: B3._

- [ ] **B5. STEP: read open shells with boundary edges.** _Decision._
  - An edge used once in an `OPEN_SHELL` gets a free twin. `pair_twins` in
    `crates/step/src/import/model.rs` refuses it today (`EdgeNotPaired`).
  - An edge used once in a `CLOSED_SHELL` is still refused, naming it.
  - Used twice: a pair, as now. Used three times: refused, as now.
  - The model gives the kind: `SHELL_BASED_SURFACE_MODEL` is a sheet. So a
    two-sided sheet that we wrote earlier still reads as before, with both
    faces, as a sheet with no free edge. Rejected: merging
    the two faces, which is a repair nobody asked for.
  - **Decision:** the file has no entity for a free halfedge, so no name to
    carry its stable ID. It gets a new ID above every restored one. Rejected:
    packing a second ID into the `EDGE_CURVE` name.
  - **Oracle:** hand-written files for the square, the annulus and the tube;
    counts by hand.
  _Depends on: B2, B4._

- [ ] **B6. STEP: write by kind and boundary.**
  - Kind picks the model: a solid is a `MANIFOLD_SOLID_BREP`, a sheet a
    `SHELL_BASED_SURFACE_MODEL`.
  - Free edges pick the shell: `CLOSED_SHELL` without any, `OPEN_SHELL` with.
  - A two-sided sheet stored as a solid keeps today's `is_sheet` answer until
    B7, so no golden file changes here.
  - **Oracle:** new golden files for a one-sided square and for an open box,
    the case `is_sheet` gets wrong; each reads back to an equal body, except
    for the IDs B5 describes.
  _Depends on: B5._

- [ ] **B7. One-sided sheet fixtures; drop `is_sheet`.** _Changes expected values._
  - The `square_sheet` example, its JSON fixtures, `usage.md` and the STEP
    golden become one-sided sheets with one face. Keep the old JSON and the old
    `.stp` as tests that earlier files still load.
  - A two-sided sheet stays legal in `topology`: it is what the Euler
    operators pass through. It is no longer how a finished sheet is stored.
  - `is_sheet` and `can_enclose_alone` stop choosing the shell type. A solid
    whose faces all lie on one plane has no volume, so export refuses it and
    says to set its kind.
  - Changes expected values in existing tests: log in test-changes.md, flag.
  - **Oracle:** counts of the new sheet by hand; the old JSON still loads.
  _Depends on: B6._

### T. Tolerance on vertices and edges

The code has one `Tolerance` passed in by the caller, and
`ImportedBody::tolerance` for a whole imported body.

- [ ] **T1. Storage, setters and records.** _Decisions._
  - `Vertex` and `Edge` each hold an optional linear tolerance in mm. None
    means the session's. The value used is the larger of the two.
  - `Body::set_vertex_tolerance` and `set_edge_tolerance` take a positive
    finite value, or `None`.
  - In records, left out when absent: existing JSON is unchanged.
  - Operators: a new entity has none; splitting an edge copies its value to
    both pieces; merging entities keeps the larger.
  - A helper in `numeric` gives a `Tolerance` with at least a given linear
    value. `coincident` is unchanged and still exact: the larger of two `f64`s
    is one of them, so there is no rounding, and the test is symmetric.
  - **Decision:** linear only. Rejected: a whole `Tolerance` per entity, since
    nothing uses a per-entity angle.
  - **Decision:** fields on the entities. Rejected: a side table, which can
    fall out of step with the arena.
  - **Oracle:** hand-written JSON with and without the field.
  - **Boundaries:** zero, the smallest positive `f64`, infinity, NaN. A value
    equal to the session's and one just below it both act as the session's.
  _Depends on: B4._

- [ ] **T2. Checking with mixed tolerances.** _Decisions._
  - **Comparison.** Two vertices are compared at the larger of their
    tolerances. A vertex and the end of an edge's curve are compared at the
    larger of the vertex's and the edge's. Strict `<`, as `coincident` is now.
  - **Growth limit.** A named constant in `numeric`, provisionally **10** times
    the session tolerance, well inside the 100x guard band. A value `<=` the
    limit passes; above it, `validate()` reports the entity. Checked before
    coincidence. "Session tolerance" here is the one passed to `validate()`:
    the tolerance of the model being worked on. Provisional until tried on real
    imported files.
  - **Transitivity.** Unchanged in meaning: if A meets B and B meets C, then A
    must meet C, each pair at its own larger tolerance. So a loose vertex that
    reaches two tight, distinct vertices is a fault, and the fault names the
    loose one. Two loose vertices can be fine where two tight ones would not.
  - **`check_coincidence` (PR #91).** Its counting argument is about a graph
    and still holds. Three things change:
    - vertices are merged by position *and* tolerance, not position alone;
    - the grid's cell width comes from the largest tolerance in the body,
      which the growth limit bounds;
    - the argument that a vertex has few neighbours to compare assumes equal
      radii. Taking vertices loosest first restores it. Ties keep storage
      order, so bodies with one tolerance get today's answer.
  - **Decision:** larger of the two. Rejected: the sum, which is what
    OpenCascade uses for interference
    ([its boolean specification](https://occt3d.com/dev/doc/overview/html/specification__boolean_operations.html)).
    With equal tolerances a sum would double today's threshold and change
    every existing answer.
  - **Decision:** refuse a non-transitive group. Rejected: merging it, which
    lets vertices join up in a chain.
  - **Oracle:** brute force over all triples in the test, with distances in
    exact integer arithmetic, as the stress tests did for one tolerance.
  - **Boundaries:** a pair exactly at, just under and just over the larger
    tolerance, in both argument orders; a value exactly at the growth limit
    and one step above; speed on a dense cluster with mixed values.
  - After an operation loosens a vertex, its neighbours must be checked again:
    a loose enough vertex can make a valid body invalid. P5-22 uses this rule
    as it is, with no second version of it.
  _Depends on: T1._

### S. Shared groundwork

- [ ] **S0. The `kernel` crate, empty.**
  - Over `topology`, where bodies are built and checked as a whole. design.md's
    Crate layout gives its place.
  - A task of its own so that phases 4 and 5 can start in either order.
    Rejected: the first of P4-21 and P5-2 makes it, which leaves two tasks that
    might.
  - **Tests:** it builds on every CI target.
  _Depends on: nothing._

- [ ] **P6-1. One change report for every operation.** _Decision._
  - The type design.md describes ("One change report"), in `kernel`. The drafts call
    it the account. Each entry for the result is one of:
    - **kept:** the operand's entity, with the same ID;
    - **moved:** the same, with new geometry;
    - **piece:** the entity it is part of. The only piece left is still a piece;
    - **merged:** every entity that went into it;
    - **made:** a role, and what it was made from: entities, and entries of the
      request by index.
  - A checker that takes the operands, the result and a report: every entity has
    one entry, every ID exists, and every operand entity has one fate.
  - Joining the reports of two steps into one.
  - **Decision:** one type, with the roles as each operation's own enum. Rejected:
    a type for each operation, which the feature tree would have to know one by one.
  - **Oracle:** reports written by hand for a box cut in two, and each broken in one
    way.
  - It keeps its phase 6 label, but comes before P4-21, the first operation to
    return one. Adding it later would reopen every operation.
  _Depends on: S0._

- [ ] **S1. Invert a body.** _Decision._
  - Turn a solid inside out in one step: flip every face's sense and reverse
    every loop. Flipping the sense alone fails `validate()` with
    `WrongLoopWinding`.
  - Curves, surfaces and p-curves are untouched, and every entity keeps its
    ID. Each halfedge stays on its face with its p-curve; `next` and `prev`
    swap, and its origin becomes its twin's old origin. Free cycles reverse
    too. A marker moves to the halfedge that now starts at its corner; P4-18
    does that if this lands first.
  - Phase 5's subtract uses it. Import repair will use it for a whole shell.
  - **Decision:** whole body only. Rejected: reversing one face, which breaks
    pairing with its neighbours; and exchanging loops and p-curves between
    twins, which changes which ID is on which face.
  - A solid turned inside out passes `validate()`: no check today says which
    side is outside. The drafts plan one (S9).
  - **Oracle:** the signed volume of a box from the test's own triangles
    changes sign; inverting twice gives the same record, bit for bit.
  _Depends on: B2._

- [ ] **S2. Bodies for tests.** _Decision._
  - An unpublished crate, as `shape-checks` is, that builds a box, a cylinder,
    a block with a hole, half a cylinder and, once B4 is in, a sheet, from sizes
    and a placement. G5, G6 and G7 add a frustum, a sphere and a torus.
  - Each builder also returns the facts a test compares with: counts, area and
    volume, in closed form.
  - It is for tests only. A test reads every `Cargo.toml` in the workspace and
    fails if this crate is anything but a dev-dependency.
  - **Decision:** a crate. Rejected: a feature of `topology`, which would be
    public and become a second modelling API; and leaving the copies in
    `examples/shared/`, which other crates already reach into by path.
  - **Oracle:** the box and cylinder equal the existing JSON fixtures.
  _Depends on: nothing. Adds a workspace member; no change to protected parts
  of the root `Cargo.toml`._

- [ ] **S3. Geometric validity check.** _Decisions. Two PRs._
  `validate()` checks structure and winding. It never asks whether curves lie
  on their surfaces. Phases 4 and 5 and repair all need that answer.
  - **S3a: edges.** `Body::validate_geometry` runs `validate()`, then:
    - each p-curve has exactly its edge's parameter range, and stays in its
      surface's domain;
    - each vertex is at its edge's curve end, within the larger of the two
      tolerances;
    - the surface at the p-curve is within the edge's tolerance of the curve.
  - **S3b: loops.** Consecutive p-curves meet in `(u, v)`, at a distance that
    is under the tolerance once scaled by the surface's speed there. P4-19
    adds the marker, so write it with a place for one.
  - Distances are strict `<`, matching `coincident` and the import's gap rule.
  - Each fault names the entity, the distance, and where on the edge.
  - **Decision:** sampling. The distance is taken at a named number of points
    on each smooth piece, at equal parameters. It can miss a bump between
    samples, and the documentation says so. Rejected for now: closed-form
    cases only, which leaves out splines; and a proven bound, which needs a
    distance bound for every pair of shapes. The proven bound is the target;
    it belongs with phase 5's surface bounds.
  - **Not here:** whether a loop or body crosses itself. That waits for phase
    5's intersection code.
  - **Oracle:** bodies spoiled by a known distance: a vertex moved, a curve
    shifted, a p-curve shifted in `u` on a cylinder of known radius (distance
    `2r·sin(δ/2)`).
  - **Boundaries:** each at, just under and just over the tolerance, using
    powers of two so the distances are exact.
  _Depends on: T2. S3b after S3a._

- [ ] **S4. STEP: write splines.**
  - `B_SPLINE_CURVE_WITH_KNOTS` and `B_SPLINE_SURFACE_WITH_KNOTS`. With
    weights not all equal, the combined instance that adds
    `RATIONAL_B_SPLINE_CURVE` or `_SURFACE`.
  - Knots are written distinct with multiplicities; ours are a flat list.
  - Phase 4's bodies can't leave the kernel without this.
  - **Oracle:** golden files checked by hand for a quarter cylinder patch; a
    small de Boor evaluation in the test, from the numbers in the file, gives
    the kernel's points.
  _Depends on: 28, B6._

- [ ] **S5. STEP: read spline curves.** _Decision._
  - The entities of S4 as edges. This needs combined instances, which the
    importer refuses by name today.
  - On a plane, the p-curve is exact: the plane's map applied to the control
    points, weights and knots kept. The function is public in `nurbs`, because
    phase 4's caps need the same one.
  - Curve ends need not be at the vertices: the edge uses part of the curve,
    so find the parameters and restrict (task 26).
  - **Decision:** unclamped curves become clamped on reading (task 24's rule).
    A closed or periodic one is split at its seam vertex.
  - **Oracle:** evaluation in the test from the file's numbers; unsupported
    forms fail by name.
  - **Boundaries:** degree 25 and 26; a vertex off the curve by the tolerance.
  _Depends on: 26, 28, S4._

- [ ] **S6. STEP: read spline surfaces.**
  - Patches bounded by edges along constant `u` or `v`, which is what phase 4
    makes. An edge with the surface's own parameter gets an exact `Line2`.
  - An edge with another parameter, such as a `Circle` shared with a cylinder
    (P4-26a), has a p-curve that is straight but not evenly run. It is fitted
    (S7), with `(u, v)` from a search along that one line, and the fit error
    joins the edge's tolerance.
  - Other trimmed patches are refused by name. They need a search over the whole
    surface, which comes with phase 5.
  - A collapsed side needs the marker (P4-19, P4-31); until then refused by name.
  - **Oracle:** S4's golden files read back equal; a spline side next
    to a cylinder reads back with its circle and passes S3.
  _Depends on: S3, S5, S7, 27._

- [ ] **S7. Fit a p-curve at its edge's parameter.** _Decisions. Used by phase 4, STEP
  import and phase 5._
  - Given a curve, a surface (both as traits) and a tolerance: a `NurbsCurve2`
    `p` with `S(p(t))` near `C(t)` at the same `t`.
  - **It returns a bound on the 3D error, not the largest sampled error.**
    Between samples `h` apart, the distance is at most the sampled one plus
    `h²/8` times a bound on the second derivative of `S(p(t)) − C(t)`. That
    bound is closed form on analytic shapes, and comes from control points for
    splines. Samples are added until the bound meets the request, or a budget
    runs out: a typed error.
  - The caller may pass a function from `t` to `(u, v)`. P4-26a has one: the
    inverse angle map. Otherwise `(u, v)` comes from a closed form on an
    analytic surface (G4's formulas). A search over a whole spline surface needs
    phase 5's nearest-point code, so it is not part of this task.
  - The error meets the request with `<=`, as a fit does. S3 is strict, so a
    caller that stores the bound as the edge's tolerance stores the next `f64`
    above it. State this in both places.
  - **Where it sits.** In `fit`, right after task 32, and before P4-26a, S6, G9
    and P5-12. It doesn't need T or a body: it returns the error, and the
    caller stores it.
  - **Decision:** in `fit`. Rejected: in `topology`, which would then depend
    on the solver; and in `step`, which booleans and phase 4 don't use.
  - **Decision:** a bound. Rejected: the largest sampled error, which is an
    underestimate exactly when the fit is bad.
  - **Oracle:** an oblique ellipse on a cylinder, whose exact path is
    `v = v0 + A cos t`; its true error, checked densely in the test only, is
    never over the bound and within a stated factor of it.
  - **Boundaries:** a request just over, equal to and just under the bound of
    a given fit.
  _Depends on: 32._

### G. Ellipse, cone, sphere and torus

Rules for every shape in this track:
- Parameters follow ISO 10303-42, so import and export never convert them
  (exact formulas: source to confirm).
- Each adds its variant to the `records` crate, with a JSON round trip.
- Each passes `shape-checks`, and has an oracle in its implicit equation,
  which shares nothing with the parametric form.
- `S_u × S_v` points away from the solid side (outward for a whole sphere,
  torus or cone), as `Cylinder` does.
- Each documents its seams: a full turn has its ends on one edge used twice.
- `GeometryError` is not non-exhaustive today, so a new variant is a breaking
  change. Flag it the first time.

- [ ] **G3. `Ellipse` and `Ellipse2`.** _Decision._
  - Centre, two perpendicular axes and two radii; parameter is the angle, not
    arc length. Equal radii are allowed and stay an ellipse. Either axis may
    be the longer.
  - `Ellipse2` is the p-curve form: centre plus two non-parallel vectors, so
    it also covers an ellipse or circle seen through an affine map.
  - Full-turn and angle limits as `Circle` has them.
  - `winding()` in `validate.rs` gains the one-edge case, as `Circle2` has.
  - **Decision:** `Ellipse2` keeps the edge's angle as its parameter.
    Rejected: a rational spline, whose parameter isn't the angle, so it
    couldn't be paired with an exact `Ellipse`.
  - **Oracle:** the implicit equation; a plane cutting a cylinder at 45°, whose
    radii are `r` and `r√2`; perimeter bounds by inscribed polygons.
  - **Boundaries:** a radius at, just under and just over the extent limit;
    parallel vectors at the angular tolerance.
  _Depends on: 23a._

- [ ] **G4. Closed-form p-curves in `geometry`.** _Decision._
  - One public function: given a curve and a surface, the exact p-curve at the
    edge's parameter, or "no closed form". Moved from
    `crates/step/src/import/pcurves.rs`, where it is private, with its rule
    for making seam ends agree.
  - Used by STEP import, phase 4's caps, phase 5's intersections and S2.
  - Table of exact cases:

    | Curve on surface | P-curve |
    |---|---|
    | line, circle, ellipse on a plane | `Line2`, `Circle2`, `Ellipse2` |
    | ruling of a cylinder or cone | `Line2` |
    | circle of constant `v` on a cylinder, cone, sphere or torus | `Line2` |
    | meridian of a sphere or torus | `Line2`; on a sphere, split at the poles first |
    | ellipse cut obliquely from a cylinder or cone | none: a sinusoid. Fitted (S7) |
    | any other circle on a sphere or torus | none. Fitted (S7) |

  - **Decision:** in `geometry`. Rejected: leaving it in `step` and writing it
    again for booleans.
  - **Oracle:** the surface at the p-curve equals the curve at many
    parameters, by each side's own evaluation.
  - Cases for G3 and G5-G7 are added as those shapes land.
  _Depends on: G3. Moves existing code: import tests and golden files must not
  change._

- [ ] **G5. `Cone`.** _Decision._
  - Frame, radius at `v = 0`, and half-angle; `v` runs along the axis. One
    side of the apex only.
  - Half-angle strictly between 0 and 90°. One within the angular tolerance of
    0 is a cylinder and of 90° a plane: both refused by name. Exactly at the
    tolerance is accepted, since `is_parallel` is strict.
  - A `v` domain may end at the apex, where the normal is undefined by task
    21's rule: radius at `v` `<=` tolerance, with `L` the largest radius on
    the face.
  - **Decision (shared with task 27 and G6):** how `Surface::normal`, which
    takes no tolerance, applies that rule. Recommended: the constructor, which
    does take one, stores what is needed. Rejected: comparing with the exact
    apex or pole, since `cos(π/2)` isn't 0 in `f64`; and inventing a direction
    at the apex.
  - **Oracle:** implicit equation; the normal's angle to the axis is constant;
    lateral area of a frustum in closed form.
  - **Boundaries:** radius at `v` exactly at, under and over the tolerance.
  _Depends on: 23a._

- [ ] **G6. `Sphere`.**
  - Frame and radius; `u` the longitude, `v` the latitude in `[−π/2, π/2]`.
  - Normal undefined where `R·cos v <=` tolerance, by task 21's rule.
  - **Oracle:** `|P − C| = R`; the normal is `(P − C)/R` away from the poles;
    area of a band between two latitudes.
  - **Boundaries:** `v` at each pole; just past it is refused; `R·cos v` at,
    under and over the tolerance.
  - A whole sphere as a body is one face with a seam and a collapsed side at
    each pole (`V=2, E=1, F=1`). It needs the marker (P4-18, P4-19).
  _Depends on: G5 (its decision)._

- [ ] **G7. `Torus`.** _Decision._
  - Frame, major and minor radius, two angles. Both directions can have a
    seam: a whole torus is `V=1, E=2, F=1`, genus 1.
  - Minor radius strictly below major, by more than the tolerance: at exactly
    the tolerance the inner circle is a point by task 21's rule, so `<=` is
    refused. This is the opposite of the usual extent rule; state it.
  - **Decision:** refuse tori that touch or cross themselves, by a typed
    error. STEP has a separate entity for them, `DEGENERATE_TOROIDAL_SURFACE`,
    which OpenCascade writes
    ([its STEP guide](https://occt3d.com/dev/doc/overview/html/occt_user_guides__step.html)).
    Rejected: accepting them, since the surface crosses itself. The part
    with no self-crossing can be taken up later.
  - **Oracle:** implicit equation; area `4π²Rr` by a sum in the test.
  _Depends on: G5 (its decision)._

- [ ] **G8. Seam placement shared by all periodic surfaces.**
  - The code that shifts a face's loops by whole turns until they lie in one
    `u` range, now in `cylinder_domain` and `fit_turn` in STEP import, handles
    any surface periodic in `u`, and the torus's second direction.
  - No stress test reached its branch that moves a hole by a whole turn. This
    task tests it, on a cylinder first.
  - **Oracle:** a patch across the seam, rotated by hand so that it isn't
    across the seam, gives the same model-space points.
  - **Boundaries:** a face of exactly a full turn, just under and just over.
  _Depends on: G4._

- [ ] **G9. STEP: cone and ellipse.**
  - `CONICAL_SURFACE` and `ELLIPSE`, both ways. The half-angle is a plane
    angle, so it needs the file's angle unit (X2); no entity we read today
    has an angle in it.
  - A cone whose face reaches the apex needs the marker (P4-19). Until then both
    directions refuse it by name. G11 lifts it.
  - [`CONICAL_SURFACE`](https://steptools.com/docs/cislib/html/t_conical_surface.html)
    allows radius 0 at its origin; import handles it.
  - **Oracle:** golden files for a frustum and an obliquely cut cylinder; a
    hand-written file in degrees equals the same one in radians.
  _Depends on: G3, G5, G8, X2. The cut cylinder also needs S7 for its p-curve._

- [ ] **G10. STEP: torus.**
  - `TOROIDAL_SURFACE` both ways, with two seams. A minor radius at or above
    the major is refused by name.
  - **Oracle:** golden files for a whole torus and for a quarter-round
    fillet patch; counts by hand.
  - A torus has no pole, so this doesn't wait for the marker. Nor does it wait
    for the genus operator: import links entities directly. Only a torus built
    by operators, as a test body, needs P4-20.
  _Depends on: G7, G8._

- [ ] **G11. STEP: sphere, and cones to their apex.** _Decision._
  - `SPHERICAL_SURFACE` both ways, and a cone's face that reaches its apex.
  - Nothing is written for the marker. Import adds it where the loop's path in
    `(u, v)` jumps along a side that is all strictly within the tolerance of one
    vertex. P4-31 uses the same rule for splines.
  - **Decision:** how a whole sphere is read. Files may give it as a seam with
    two poles, as a `VERTEX_LOOP`, or as two halves. Recommended: the seam and
    marker form is what we store and write, and a `VERTEX_LOOP` is converted
    to it and reported. Rejected: storing the lone-vertex form as well, which
    gives every later algorithm two spheres to handle.
  - **Oracle:** hand-written files in each of the three forms, all with the
    same points and area.
  - **Boundaries:** a side just under, at and just over the tolerance.
  _Depends on: G6, G8, G9, P4-19._

### X. STEP files

- [ ] **X2. Units.**
  - Length: every SI prefix, and units defined by a conversion, such as the
    inch. Angle: radians and degrees. Today only the millimetre is accepted,
    and the angle unit isn't read.
  - Lengths are scaled once as they are read. The import tolerance is in mm
    whatever the file's unit, as OpenCascade's `read.precision.val` is
    ([its STEP guide](https://occt3d.com/dev/doc/overview/html/occt_user_guides__step.html)).
  - A missing length unit, or two in one context, is an error.
  - **Oracle:** one part written by hand in mm, inches and metres gives the
    same body. `1 in = 25.4 mm` exactly, but `25.4` is not an exact `f64`:
    coordinates are compared with the value rounded once.
  - **Boundary:** a gap at the tolerance in a file in inches.
  _Depends on: nothing._

---

## Later phases (not yet decomposed)

Decompose only when the phase before it is done — sizing tasks accurately
needs the code that precedes them to exist.

- **Phase 4 — construction operations.** Ruled, extruded, revolved, lofted and swept
  surfaces and bodies. Lofted free-form surfaces as the validation case. Its first
  version is ready to be added here: [drafts/phase-4.md](drafts/phase-4.md).
- **Phase 5 — boolean operations.** Face-face intersection and
  reclassification. Depends on phase 2 being solid, and on the shared tracks.
  Draft: [drafts/phase-5.md](drafts/phase-5.md).
- **Features phase — chamfers, fillets, offsets, shelling and draft.** After
  booleans and before the feature tree. Draft:
  [drafts/phase-features.md](drafts/phase-features.md).
- **Phase 6 — feature tree.** Parametric DAG, replay, persistent naming. Draft:
  [drafts/phase-6.md](drafts/phase-6.md).
- **Phase 7 — tessellation.** B-rep → triangle mesh; then rendering. Draft:
  [drafts/phase-7.md](drafts/phase-7.md).
