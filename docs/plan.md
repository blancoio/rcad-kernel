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

- [ ] **14a. `numeric`: `f64` orientation predicates.**
  `orient2d` and `orient3d` over plain `f64`, as the crate layout in the
  design doc describes for phase 1, with the signature phase 2 keeps.
  _Depends on: 13._

- [ ] **14b. The corpus.**
  Near-collinear, near-coplanar, and near-coincident inputs, recorded as
  tests with their current (phase 1, `f64`) behaviour documented — including
  the cases that fail. This is the regression target phase 2 has to fix, so
  it must exist before phase 2 starts rather than being written to match
  whatever phase 2 produces.
  _Depends on: 14a._

---

## Phase 2 — exact arithmetic

- [ ] **15. `numeric`: exact orientation predicates.**
  Add the `robust` crate. Implement `orient2d` and `orient3d` over it.
  (`incircle`/`insphere` are Delaunay predicates and belong with
  tessellation — not this task.) Unit tests against the hard cases from
  task 14.
  _Depends on: 14b._

- [ ] **16. Swap `Tolerance` internals to exact predicates.**
  Replace the `f64` comparisons behind `Tolerance` and `validate()` with
  calls into task 15. No call-site changes — if this task needs to touch
  call sites, task 2 got the abstraction wrong and that's worth saying in
  the PR.
  _Depends on: 15._

- [ ] **17. Re-run and update the degenerate corpus.**
  The cases documented as failing in task 14 should now pass. Any that
  don't are a real finding — document why rather than adjusting the test.
  _Depends on: 16._

---

## Later phases (not yet decomposed)

Decompose only when the phase before it is done — sizing tasks accurately
needs the code that precedes them to exist.

- **Phase 3 — NURBS.** B-spline/NURBS curves and surfaces, knot machinery,
  de Boor evaluation, `fit` crate for point-set approximation.
  Planning brief: [drafts/phase-3.md](drafts/phase-3.md), a draft to be
  expanded into tasks by a capable model (Opus-equivalent or better). Its
  tasks are not approved until they are listed here.
- **Phase 4 — construction operations.** Loft/skin, sweep, ruled surfaces.
  Lofted free-form surfaces as the validation case.
- **Phase 5 — boolean operations.** Face-face intersection and
  reclassification. Depends on phase 2 being solid.
- **Phase 6 — feature tree.** Parametric DAG, replay, persistent naming.
- **Phase 7 — tessellation.** B-rep → triangle mesh; then rendering.
