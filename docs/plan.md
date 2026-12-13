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

- [ ] **22. Shared shape checks that work for splines.**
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

- [ ] **23a. Move records to a `records` crate.** _Decision._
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

- [ ] **25. Curve derivatives, `impl Curve`, and `NurbsCurve2`.**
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

- [ ] **30. Crate, parameters and solver.** _Decisions._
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
- [ ] **35. Export analytic bodies.** _Decision._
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
- [ ] **36. Part 21 reader.**
  Parse a Part 21 file into untyped instances: header, instance numbers,
  references, every value kind, comments. No AP242 meaning yet. Errors give a
  line and column, never panic. Tests: a malformed-input corpus (truncated,
  unbalanced, bad escapes, dangling and duplicate references, huge numbers);
  reading 35's golden files back.
  _Depends on: 34._
- [ ] **37. Import analytic bodies.** _Decision._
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

## Later phases (not yet decomposed)

Decompose only when the phase before it is done — sizing tasks accurately
needs the code that precedes them to exist.

- **Phase 4 — construction operations.** Loft/skin, sweep, ruled surfaces.
  Lofted free-form surfaces as the validation case.
- **Phase 5 — boolean operations.** Face-face intersection and
  reclassification. Depends on phase 2 being solid.
- **Phase 6 — feature tree.** Parametric DAG, replay, persistent naming.
- **Phase 7 — tessellation.** B-rep → triangle mesh; then rendering.
