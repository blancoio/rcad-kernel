> Note (2026-12-12): phase 1 and phase 2 are done, phase 3 has tasks 21 and 23 done, and the STEP track has task 34 done. Statements below about open phase 2 tasks, or the face-sense choice being pending, are out of date: task 20 chose a per-face `same_sense` flag (`Face::same_sense`, `Body::set_face_sense`). See docs/STATUS.md.

# Planning brief: phase 5 (boolean operations)

> **Draft. Nothing here is approved.** `docs/plan.md` and `docs/design.md` are
> protected and change only when the owner says so. plan.md says a phase is
> decomposed only when the phase before it is done; the owner asked for early
> planning, so this brief is a guess made with phases 2 to 4 unfinished. Task
> numbers 70 and up are candidates. Phase 4 is planned separately and takes the
> numbers below 70. Sizes marked (?) below are the least certain.

Snapshot: `gpullela/dev` as read on 2026-12-12. Phase 1 done. Phase 2: done,
tasks 15 to 20 (orientation and vertex coincidence are exact, and `validate()`
checks loop winding). Phase 3: tasks 21 and 23 done, the rest open. Check every claim about the code against the tree when this is
picked up.

Sources in section 3 were listed **from memory and not opened** (as plan.md says
of phase 3's). Check each against the text before citing it in decisions.md.

## 1. Goal and scope

**Goal.** `kernel::boolean(a, b, op, options)` for union, intersection and
subtraction of two solid bodies, by face-face intersection and reclassification
(design.md, "Boolean operations"). The result passes `validate()` at the
operands' tolerance, or the call returns a typed error. A wrong body is worse
than an error.

**In scope**
- Surface-surface, curve-surface and curve-curve intersection, as tolerant
  geometry, in a new geometry-level crate.
- Face splitting, vertex and edge imprinting, classification (in, out, on-same,
  on-opposite), result assembly.
- Analytic operands (planes, cylinders) first, then NURBS faces from phases 3
  and 4.
- Provenance (which result face came from which operand face, by stable ID), so
  phase 6's persistent naming has something to hold.

**Out of scope**
- Healing, import of dirty geometry (design.md non-goals).
- Non-manifold results (see Q7), n-ary booleans, imprint-only or section APIs,
  tessellation, feature tree.
- A user-pluggable algorithm (design.md says no). Only tolerance is exposed.
- Offsets, blends, shelling.

Phase 4 surfaces are assumed to be `NurbsSurface` from phase 3 (clamped,
positive weights, degree at most 25), with phase 4's collapsed-boundary
representation (drafts/phase-3.md Q2) and curve reversal.

## 2. What phase 5 needs, and gaps in the plans

### From phase 2 (tasks 17 to 20)

- 17, 18: exact coincidence, used by `validate()`. Vertex merging in boolean
  results must use the same predicate, or `validate()` rejects what we build.
- 19: the audit. Phase 5 adds many new comparisons; they must be classified
  against the same line.
- 20: how a face knows its solid side. **Booleans flip faces** (subtract uses B
  reversed), so this decision constrains phase 5. See Q6.
- `orient3d` exact (done) covers planar classification. Nothing exact exists for
  a point against a cylinder or sphere. **Gap: task 71.**

### From phase 3 (tasks 21 to 33)

Needed and planned: evaluation and derivatives (24, 25, 27); knot insertion and
trimming (26, 28); the break list and undefined-normal rule (21); records (23a,
28); least-squares and approximating curves (31, 32), surface fits (33).

Gaps, none in the current plan:

| Gap | Why phase 5 needs it | Task |
|---|---|---|
| Closest point and parameter inversion on curves and surfaces | Newton correction onto both surfaces; mapping a 3D point to (u, v). The `Surface` trait has only forward evaluation | 75, 76 |
| Derivative (hodograph) curves and surfaces, normal cones, convex-hull bounds | Flatness and "no intersection here" tests in subdivision | 77 |
| Splitting a NURBS surface at u or v | Subdivision. 28 inserts knots but names no split or sub-surface | 77 |
| Restricting a curve to a sub-range (`Line`, `Circle`, `Ellipse`, NURBS), 3D and 2D | Splitting an edge needs two edges from one curve, with p-curves still sharing the parameter. 26 trims NURBS only; `Edge` holds one `Arc<dyn Curve>` | 74 |
| `Ellipse` (and `Ellipse2`) | Plane against an oblique cylinder is an ellipse. Only `Circle` exists | 73 |
| `Sphere`, `Cone`, `Torus` | design.md lists them as analytic; its open questions ask when they land. Realistic booleans need them | 113 (conditional) |
| Rigid transform of a body | Tests, corpus and users place the second operand; builders make axis-aligned bodies at the origin | 80 |
| Per-entity tolerance on vertices and edges (Tier 2) | design.md says it is "not implemented in phase 1"; `validate()` takes one `Tolerance`. Booleans create vertices and edges whose error is the intersection error | 78 |
| Volume of a B-rep and point containment as test oracles | Volume identities and the membership check below | 83, 84 |
| Curve-curve intersection in 2D and 3D | Intersection p-curves against loop edges; edge against edge | 89 |
| Fitting a p-curve at its edge's parameter | plan.md defers it to phase 5 (about 500 lines in the brief) | 94 |
| Interval arithmetic | Certified "no root" and bounds in subdivision | 72 |

### From phase 4

Assumed: curve reversal (twin halfedges need opposite directions), exact
`Line`/`Circle` to NURBS, per-edge tolerance, collapsed-boundary representation,
knot removal (simplifies fitted intersection curves). **Ask the phase 4
planner** whether it takes 78 (per-entity tolerance), 80 (body transform) and
113 (sphere, cone, torus). They overlap.

### From topology (tasks 8, 9, 10; existing Euler operators)

Existing: MVFS, MEV, MEF, KEMH and inverses. Missing for booleans:

- **Split an edge at a vertex** (SEMV and its inverse): task 79. MEV only grows
  a new edge from an existing vertex.
- **Assembling the result**: no operator removes one face from a closed shell, or
  joins two boundary edges. See Q4 and task 82.
- **Moving an inner loop to another face** after a face is split: in task 102.
- KFMRH (through-hole) is noted in plan.md as waiting for the first genus-above-0
  construction. Box minus a through-cylinder is that construction. If Q4's
  sewing is chosen it is covered without a new Euler operator.

## 3. Research

For each, the claim to check and where it lands. All unopened.

**Surface-surface intersection**
- Patrikalakis and Maekawa, *Shape Interrogation for Computer Aided Design and
  Manufacturing* (Springer, 2002): the survey this brief leans on. Marching,
  subdivision, algebraic and interval methods; topology determination (how many
  branches, loops, isolated points); singular and tangential points.
- Barnhill, Farin, Jordan and Piper, "Surface/surface intersection", CAGD 4
  (1987); Barnhill and Kersey, "A marching method for parametric
  surface/surface intersection", CAGD 7 (1990). Marching tracer, step control
  (task 92).
- Bajaj, Hoffmann, Lynch and Hopcroft, "Tracing surface intersections", CAGD 5
  (1988). Starting points, turning points and closed loops (task 91, 93).
- Grandine and Klein, "A new approach to the surface intersection problem",
  CAGD 14 (1997). Topology-first approach: find all branches, then trace.
- Sederberg and Meyers, "Loop detection in surface patch intersections", CAGD 5
  (1988). Normal-cone test for "no closed loop inside this patch pair" (task 77, 91).
- Houghton, Emnett, Factor and Sabharwal, divide-and-conquer surface
  intersection, CAGD 2 (1985); Sederberg and Nishita, Bezier clipping, CAD 22
  (1990): subdivision and clipping (tasks 88, 90).
- Krishnan and Manocha, "An efficient surface intersection algorithm based on
  lower-dimensional formulation", ACM TOG 16(1) (1997). Substituting a
  parametric surface into an implicit one reduces the problem to a 2D zero set.
  Useful for plane or quadric against NURBS (task 95 option).
- Hu, Maekawa, Patrikalakis and others, interval algorithms for curve and surface
  intersection (CAD, 1996 and 1997). Certified results; ties to task 72.
- Levin (CACM 1976) and Miller and Goldman (CVGIP 1995) on conics in
  quadric-quadric intersection: the analytic cases (tasks 86, 87, 113).

**Boolean operations and solids**
- Requicha and Voelcker, "Boolean operations in solid modeling: boundary
  evaluation and merging algorithms", Proc. IEEE 73(1) (1985); Requicha and
  Tilove on set-membership classification and regularised operations. The
  split, classify, select framework, and the on-same, on-opposite rules.
- Hoffmann, *Geometric and Solid Modeling* (1989), chapters on boundary
  evaluation and robustness; Hoffmann, "The problems of accuracy and robustness
  in geometric computation", IEEE Computer 22(3) (1989). Why topology and
  geometry disagree, and consistency strategies.
- Mantyla (1988), already cited in design.md. Euler operators, sewing.
- Krishnan, Manocha, Gopi, Culver and Hoff, "BOOLE": boundary evaluation for
  sculptured solids (Int. J. Comput. Geom. Appl., 2001). Shows the pipeline on
  NURBS faces.

**Tolerance and robustness**
- Jackson, "Boundary representation modelling with local tolerances", ACM Solid
  Modeling (1995): the tolerant-modeling reference for design.md's Tier 2.
- Segal, "Using tolerances to guarantee valid polyhedral modeling results",
  SIGGRAPH 1990: consistent merging and why vertex clustering is not transitive.
- Shewchuk, adaptive predicates (DCG 1997), already used in task 16. Yap,
  "Towards exact geometric computation" (CGTA 1997) and Kettner, Mehlhorn,
  Pion, Schirra and Yap, "Classroom examples of robustness problems in
  geometric computations" (2008): where filtered predicates stop being enough.
- Edelsbrunner and Muecke, "Simulation of Simplicity", ACM TOG 9(1) (1990):
  design.md reserves it for intersection-curve construction. See Q3.

**Prior kernels: rationale only, no code.** OpenCascade's Boolean user guide
(general fuse, fuzzy value as an additive tolerance, common blocks for coincident
edges) and Parasolid and ACIS documentation (intersection curves kept as a
fitted spline with the two surfaces and per-edge tolerance) describe choices
close to Q1 to Q3. These descriptions are recalled, not read. Read them,
restate in decisions.md in our own words with attribution, and stop and ask if a
task seems to need more than rationale.

## 4. Questions for the owner

Ordered by when they block work. Each is expensive to reverse unless noted.

**Q1. How is an intersection curve represented?** Blocks 85. Phase 3's
decision "p-curves share the edge curve's parameter" binds every option.

| Option | For | Against |
|---|---|---|
| **A. Exact analytic type where one exists (line, circle, ellipse); otherwise a fitted `NurbsCurve` in 3D plus fitted p-curves on both faces, with the fit error stored as the edge's tolerance** (recommended) | Reuses `Curve`, `Curve2`, records and STEP paths as they are. Analytic cases stay exact | Error is baked in: a later boolean sees the fitted curve, not the true one. Needs per-entity tolerance (78) |
| B. Always fitted NURBS, including conics | One code path | Throws away exactness for plane and cylinder, against design.md's dual-representation rule |
| C. A lazy curve that holds both surfaces and refines by Newton on each evaluation | No baked-in error | Holds `Arc`s to surfaces, so records and serialization get a new kind of dependency, and evaluation cost and failure modes appear in every caller |

**Q2. Where does the code live?** Blocks 70. design.md names only `kernel`.
Recommended: a new `intersect` crate over `numeric`, `geometry` and `nurbs`
(surface, curve intersection, tracing, fitting calls; no topology), and boolean
topology in `kernel`. Rejected: everything in `kernel`, because intersection is
testable on bare surfaces and `nurbs` and `fit` already show that split pays.
Cost: an edit to design.md's crate layout (protected; needs approval). Cheap to
reverse early, expensive after callers exist.

**Q3. Tangent, coincident and singular cases.**

| Option | For | Against |
|---|---|---|
| **A. Staged** (recommended). v1 handles coincident analytic faces (coplanar, same cylinder) with on-same and on-opposite classification, since stacked and shared faces are the common CAD input. Tangency of analytic pairs is exact (a line where a plane touches a cylinder). Tangent NURBS pairs, near-singular marching and coincident NURBS return a typed error (`Tangential`, `CoincidentSurfaces`, `Singular`) naming the faces. SoS only for exact-predicate ties on planar data | Every reported result is valid; each error is a recorded limit to lift later | Some real inputs rejected |
| B. Perturb an operand by a small offset until it is generic | Always an answer | Changes geometry beyond tolerance; breaks feature history and "A minus A" |
| C. Symbolic perturbation everywhere | Always an answer, consistent | Needs one global ordering of every input and exact implicit predicates for curved faces; not available for NURBS |

**Q4. How is the result body assembled?** Blocks 82 and 106. design.md says all
construction goes through Euler operators; no existing operator deletes one face
or joins two boundary edges.

| Option | For | Against |
|---|---|---|
| A. In place on a merged two-shell body: split, then delete rejected faces, then weld | Reuses the existing structure | Needs "kill face" and "weld" operators the current set can't express; leaves open shells between steps |
| **B. Build a new body from kept faces: each fragment becomes a single-face sheet through Euler operators, then a new `sew` operator joins boundary edge pairs (merging vertices and shells), with the pairing taken from the imprint step's identities, not from geometry** (recommended) | Pairing is by identity, so it cannot disagree with tolerance. Covers genus change. Euler-Poincare check at every sew | A new operator family; design.md's "Euler operators only" needs a sentence to cover it. Least certain size in this brief |
| C. Add a general "from face soup" builder that bypasses Euler operators | Short | Directly against the design rule |

**Q5. Per-entity tolerance (Tier 2).** Needed by Q1 A. Options: tolerance on
`Vertex` and `Edge` as a stored value (recommended; `validate()` uses the larger
of the two entities' values for coincidence, never the session value alone);
rejected: a side table, which every operation would have to carry. Also
decide the **growth cap**: a boolean may only raise an edge's tolerance to at
most 100 times the session value (design.md's guard band), else
`ToleranceExceeded`. Option to raise the cap later.

**Q6. Reversing a face for subtract.** Follows task 20. If the surface normal
must point out of the solid, subtract needs a reversed surface (a wrapper type,
and a record for it). If a face carries a sense flag, subtract flips the flag.
Recommended: whichever 20 picks, and Q6 adds no separate decision. Flagged
because the cost of 20's choice shows here.

**Q7. Degenerate results.** Recommended: empty result is a valid, empty
`Body`; disjoint lumps are several shells of one body; results where operands
touch only along an edge or at a vertex return `NonManifoldResult`. Rejected:
building non-manifold results, since halfedge was chosen for manifold-only
(design.md).

**Q8. The validation corpus (where it lives and what it can assert).**
Recommended, three layers, all in-repo and generated by code:
1. Hand-built cases with closed-form volumes (box and box, box and cylinder,
   cylinder and cylinder).
2. A near-degenerate corpus written before the algorithm, recorded with the
   current answer as task 14b did (tasks 96).
3. Seeded random placements, checked against an independent oracle: a CSG
   membership function written from the primitives' parameters, with no shared
   code, compared on random points outside a tolerance band of every face.
Rejected: comparing against another kernel's output (licensing, and nothing
reproducible), and `proptest` (decision in PR #46).

**Q9. Do spheres, cones and tori come first?** design.md leaves the order open.
Recommended: no. Phase 5 starts with planes and cylinders, then NURBS; task 113
follows when those surfaces exist. A body with a cone apex needs phase 4's
collapsed-boundary decision first.

**Q10. How are near-coincident but intended-distinct features treated?**
Recommended: the guard band is a precondition, not a repair. Inputs with
unrelated features closer than 100x tolerance may return `GuardBandViolation`
rather than a result; `options.tolerance` is the only knob. Cheap to change.

## 5. What "phase 2 solid" must mean before phase 5 starts

Concretely, all of these, checked and recorded in STATUS.md:

1. Tasks 17 to 20 merged and each passed its breaker pass. Orientation and
   coincidence are exact for every finite input (the integer fallback), and the
   corpus in `crates/numeric/tests/degenerate.rs` and
   `crates/topology/tests/degenerate.rs` asserts exact answers with no
   "known wrong" cases left.
2. Task 19's audit exists, and every remaining `f64` comparison in `geometry`
   and `topology` is listed as tolerant modeling with a reason.
3. `validate()` checks loop winding with an exact predicate (20), so a boolean
   result can be judged by it.
4. Exact predicates are fast enough on degenerate input: the filter plus
   expansion path from PR #62 is measured at the sizes booleans need (tens of
   thousands of calls per face pair); a recorded budget exists.
5. The decision on a face's solid side (20) is made and implemented.
6. Per-entity tolerance exists (78) so `validate()` agrees with how booleans set
   tolerances. If phase 4 takes it, it is merged first.
7. Transitivity check scales: PR #43's grid check stays near linear on bodies
   with 10^5 vertices (measured).

Phase 3 must also be solid in the parts above: 21 to 29 merged, 30 to 33 merged
at least for curves, the shared shape checks (22) in place, records (23a) moved.
Phase 5's wave 1 can start without 30 to 33 only for analytic pairs.

## 6. Candidate tasks

Waves run in parallel inside a wave; waves are ordered by dependency. Sizes use
the phase 3 scale (S under 400 lines, M 400 to 650, L more, which should be
split). (?) marks the least certain.

### Wave 0: groundwork (no intersection code yet)

| # | Crate | Task and tests | Depends on |
|---|---|---|---|
| 70 | docs, workspace | Decision: Q1, Q2, Q4; empty `intersect` and `kernel` crates, error enums, `BooleanOptions`. design.md edit needs approval. Tests: crates compile; `deny` passes. S | Q1, Q2, Q4 answered |
| 71 | `numeric` | Exact sign of an implicit function at a point: plane, sphere (`\|p-c\|^2 - r^2`), cylinder (`\|(p-a) x d\|^2 - r^2 \|d\|^2`), from stored `f64` parameters, on the existing integer path. Tests: at, one ulp inside, one ulp outside the surface; scales 1e-5 to 1e6 mm; against a rational reference computed in the test. S | 16 |
| 72 | `numeric` | `Interval` (outward rounding by one ulp), `+ - * /`, `sqrt`, sign test returning `Positive/Negative/Unknown`. Tests: containment of the true value for random operands; width growth bounded. S | none |
| 73 | `geometry`, `records` | `Ellipse` and `Ellipse2`, records, contract checks. Tests: circle as the equal-axes case; derivatives vs finite differences (shared checks); closed-form arc length points. M | 22, 23a |
| 74 | `geometry`, `nurbs` | `restricted(range)` on `Curve` and `Curve2`: `Line`, `Circle`, `Ellipse`, NURBS (via 26). Tests: equal points at equal parameters; range ends at, just inside, just outside the domain; a p-curve and its edge curve restricted by one range still agree. M | 26, 73 |
| 75 | `geometry` | Closest point and parameter inversion for `Line`, `Circle`, `Ellipse`, `Plane`, `Cylinder` (new methods; decide trait default `Unsupported`). Tests: points on the shape return their parameter; off-shape points vs brute-force sampling; seam and domain edge cases. M | 73 |
| 76 | `nurbs` | Closest point and inversion for NURBS curves and surfaces: subdivision seeding, bounded Newton, error if not converged. Tests: exact arc and sphere patch (closed forms); points far outside, on the boundary, near a fold. M (?) | 25, 27, 72 |
| 77 | `nurbs` | Hodograph curves and surfaces, normal cone of a patch, surface split at u or v. Tests: derivative of the hodograph matches `derivatives`; split pieces match the original at equal parameters; normal cone contains sampled normals. M | 26, 28 |
| 78 | `topology` | Per-entity tolerance on `Vertex` and `Edge`; `validate()` uses it; record format change (flag in PR). Tests: coincidence at, just under, just over the larger of two tolerances; transitivity across mixed tolerances. M (?) | 18, 19 |
| 79 | `topology` | Split an edge at a vertex (SEMV) and its inverse (KEV): new vertex, edge halves, both p-curves restricted. Tests: Euler count after each; `validate()`; split at both ends refused; random split sequences (seeded) on the box and cylinder. M | 74, 9 |
| 80 | `topology`, `geometry` | Rigid transform of a body, with geometry transformed shape by shape. Tests: transformed box validates; a transformed cylinder keeps its seam; volume and area unchanged. M | 5 |
| 81 | `topology` | Reverse a face: whichever form task 20 chose. Tests: winding reverses, `validate()` passes, double reverse is identity. S | 20 |
| 82 | `topology` | `sew`: join two boundary halfedges into an edge (merging vertices, and shells when they differ). Tests: sew two squares into a two-face shell; closed-box assembly from six sheets; Euler count; refusing mismatched curve ends beyond tolerance, exactly at, just under, just over. M (?) | 79, Q4 |
| 83 | test-support | Independent oracle: CSG membership (`inside(p)` from primitive parameters), body generators with placements. Tests of the oracle itself on known points. S | 80 |
| 84 | test-support | B-rep volume by the divergence theorem (planar faces exact, cylinder by closed form, NURBS by Gauss quadrature). Tests: box, cylinder, the 3-4-5 body; volume invariant under transform. M | 80 |

### Wave 1: intersection (`intersect` crate; needs wave 0)

| # | Crate | Task and tests | Depends on |
|---|---|---|---|
| 85 | `intersect` | Result types (`Empty`, `Curves`, `Points`, `Coincident`) and the **verifier** used by every later test: every sampled point of a result is within tolerance of both surfaces, p-curves land on the 3D curve, and branches cover what a dense independent sampling finds. Tests: the verifier rejects hand-corrupted results. M | 70, 76 |
| 86 | `intersect` | Plane-plane and plane-cylinder, closed form: line, two lines, circle, ellipse, tangent line, empty, coincident. Thresholds are explicit: distance exactly the linear tolerance (strict `<` as in task 17), one ulp under and over; normals parallel at exactly the angular tolerance, under, over. Plane tilted 1e-11, 1e-9, 1e-5 rad against a cylinder axis. M | 71, 73, 85 |
| 87 | `intersect` | Cylinder-cylinder analytic cases: parallel axes (lines), coaxial (coincident or empty), equal radii with crossing axes (two ellipses). Other cases fall through to task 95. Tests: as 86, plus tangent cylinders (distance = r1 + r2 at, under, over tolerance). M | 86 |
| 88 | `intersect` | Curve-surface intersection: line and circle against plane and cylinder in closed form; general by subdivision and Newton. Tests: tangent contact at the threshold, a root at a knot, a root at the domain end, a double root. M (?) | 75, 76, 72 |
| 89 | `intersect` | Curve-curve, 2D and 3D: closed forms for line and circle pairs; general by subdivision. Tests: tangent, endpoint touch within tolerance, overlapping (coincident) arcs. M | 88 |
| 90 | `intersect` | Patch hierarchy: Bezier decomposition, bounding boxes inflated by tolerance, paired traversal, candidate leaf pairs. Tests: boxes touching exactly at tolerance (inflation rule `<=`/`<` explicit), shared edges between pieces of one surface, count of pairs vs brute force. M | 77 |
| 91 | `intersect` | Seed points: flat-enough patch pairs by normal cone, Newton on the three equations in four unknowns, seeds on patch boundaries by 88, interior closed-loop seeds. Tests: every known branch of a sphere-plane and torus-like NURBS pair gets a seed; no seeds for disjoint patches. M (?) | 88, 90 |
| 92 | `intersect` | Tracer for transversal branches: tangent from `n1 x n2`, predictor-corrector, step from curvature, stops at a face boundary or on closing. Tests: against the 86 closed forms (plane-cylinder as NURBS) to tolerance; step-size bound; angular tolerance boundary on `\|n1 x n2\|`. L, split if needed (?) | 91 |
| 93 | `intersect` | Tracer extras: closed loops, turning points, branch-point and near-tangent detection with the typed errors of Q3, two branches meeting. Tests: concentric tori and NURBS cylinders crossing at a figure-eight; each error reproduced at its threshold. L (?) | 92 |
| 94 | `intersect`, `fit` | Build the curve: fit 3D curve to traced points (31, 32), then fit p-curves on the same parameter ("fitting a p-curve at its edge's parameter"), error bounded between points and checked by the verifier. Tests: `S(p(t))` vs `C(t)` at, just under and just over the fit tolerance; fit failure is an error. M (?) | 32, 93 |
| 95 | `intersect` | `intersect_surfaces` dispatcher: analytic-analytic, analytic-NURBS, NURBS-NURBS; policy of Q3. Option inside this task: plane against NURBS as a 2D contour (Krishnan and Manocha). Tests: dispatch table; each error type; symmetry `intersect(a,b)` vs `intersect(b,a)` with the parameters swapped. M | 87, 94 |
| 96 | tests | **Near-degenerate boolean corpus**, written before wave 2 as task 14b was: recorded, with current outcomes, including expected failures. Cases: faces coincident, off by 0.5, 1.0, 2.0 times tolerance and by the 100x guard band; box corner touching an edge; cylinder tangent to a plane; slivers of 1e-4 mm; operand far from origin (1 km). S | 83 |

### Wave 2: face-level algorithm (`kernel`)

| # | Crate | Task and tests | Depends on |
|---|---|---|---|
| 97 | `kernel` | `boolean` signature, `Operation`, `BooleanOptions`, `BooleanError`; face-pair broad phase (bodies' face boxes, inflated by tolerance). Tests: pair counts vs brute force; boxes touching at exactly the inflation. S | 70, 95 |
| 98 | `kernel` | Trim each face-pair intersection to both faces: clip the result's p-curve against the face's loops in (u, v), including seam crossings. Tests: a curve crossing a hole; ending exactly on a loop edge; on a seam; a curve entirely inside, entirely outside. M (?) | 89, 97 |
| 99 | `kernel` | Imprint vertices: gather endpoints and edge crossings, cluster within tolerance (exact coincidence), give each vertex a tolerance at least the cluster radius; non-transitive clusters are a typed error. Tests: three points A~B, B~C, A not~C at the threshold; clusters spanning 100x tolerance rejected. M | 78, 98 |
| 100 | `kernel` | Split edges at imprinted vertices, both sub-edges keep their p-curves on both faces. Tests: Euler count and `validate()`; a vertex at an edge end moves nothing; two imprints on one edge in either order. S | 79, 99 |
| 101 | `kernel` | Split faces along open chains (endpoint to endpoint): planar graph in (u, v), MEF. Tests: a plane cut by one line, two parallel lines, a cylinder cut across and along; chain along an existing edge. M (?) | 100 |
| 102 | `kernel` | Split faces by closed curves and islands; reassign inner loops by containment (exact on planar loops, tolerance on curved). Tests: circle inside a square, tangent-internal circle (error), hole ends up in the right fragment. M (?) | 101 |
| 103 | `kernel` | Point-in-body classification: ray casting, ray chosen to avoid edges and vertices by retrying, exact for planar bodies via 71 and `orient3d`; result `In/Out/On`. Tests: against the oracle (83) on the box, cylinder and bodies with holes; points exactly on a face, edge, vertex; at tolerance and 100x guard band. M | 71, 88, 83 |
| 104 | `kernel` | Classify fragments: one sample per connected region (flood fill across uncut edges), checked against a ray per region; disagreement is an error. `On` regions split into same and opposite by normal. Tests: every region of a box-box pair; both disagreement paths. M | 102, 103 |
| 105 | `kernel` | Coplanar overlap: faces on the same plane split by each other's boundaries (planar-only), so on-same and on-opposite regions exist. Tests: stacked boxes (full overlap), partial overlap, touching along an edge only, offset by tolerance (at, under, over). M (?) | 102 |
| 106 | `kernel` | Selection table for union, intersection, subtract over In, Out, On-same, On-opposite; flips B's faces for subtract (81). Tests: full table as a test over all 3 x 4 x 2 entries; A minus A is empty; A union A is A. S | 104, 105, 81 |
| 107 | `kernel` | Assemble the result (82): sheets from kept fragments, sew by imprint identities, empty and multi-shell results (Q7), `NonManifoldResult`, provenance map by stable ID, final `validate()`. Tests: result of box-box matches oracle volume; touching edge returns the error; every result face has a recorded parent. L, split into assemble and provenance if needed (?) | 106, 82 |
| 108 | `kernel` | End-to-end: box with box (generic, shared faces, shared edges). Tests: volume identities `V(A u B) = V(A) + V(B) - V(A n B)`, `V(A - B) = V(A) - V(A n B)`; `A u B = B u A` by membership oracle; `A n B = B n A`; `A - A` empty; `A u A = A`; JSON round trip then `validate()`. M | 107, 84 |

### Wave 3: curved operands and hardening

| # | Crate | Task and tests | Depends on |
|---|---|---|---|
| 109 | `kernel` | Box with cylinder: blind hole, through hole (genus 1), cylinder protruding, tangent. Tests: volume against closed forms; membership oracle; through hole's genus count. M | 108, 87 |
| 110 | `kernel` | Cylinder with cylinder: parallel, perpendicular crossing (the quartic: through 95), equal radii. Tests as 109. M (?) | 109, 95 |
| 111 | tests | Seeded random-placement suite: random box and cylinder pairs at random orientations (via 80), identities above, plus de Morgan style `A - (B u C)` vs `(A - B) - C` by membership. Fixed seeds. S | 108, 110 |
| 112 | `kernel` | NURBS operands from phase 4 (lofts, sweeps): box with a lofted solid, plane against a free-form patch, tangent-near cases returning the typed errors. Tests: volume by Gauss quadrature vs analytic where the loft is a known shape; near-cusp edge. L (?) | 95, 108, phase 4 |
| 113 | `intersect`, `kernel` | Conditional on sphere, cone, torus existing: their analytic pairs (conic sections, per Miller and Goldman) and boolean ladder. Split once those types are known. L (?) | phase 4 or later |
| 114 | `kernel` | Tolerance growth: cap at 100x (Q5), `ToleranceExceeded`, `GuardBandViolation` (Q10). Tests at cap exactly, just under, just over; a chain of ten booleans never exceeds the cap or errors cleanly. S | 108 |

45 candidate tasks (70 to 114), of which 82, 92, 93, 107, 112, 113 are
probably more than one review and likely to split.

### Parallelism

- Wave 0: 71, 72, 73 start immediately; 74 and 75 after 73; 76 and 77 once the
  nurbs tasks are in; 78, 79, 80, 81 independent of each other after their
  prerequisites; 82 after 79 and the Q4 answer; 83, 84 after 80.
- Wave 1: 85 first; then 86, 87 (analytic), 88, 89, 90 in parallel; 91 to 94 in a
  chain; 95; 96 any time after 83.
- Wave 2 is mostly serial (97 to 108) with 105 alongside 103 and 104.
- A breaker pass follows each bundle, as plan.md's "Broken on purpose" says:
  aimed at 95 (hostile surfaces, NaN, tangent, coincident), at 99 (cluster
  chains), and at 107 (random sequences).

## 7. Risks

1. **The tracer (92, 93) is the largest unknown.** Marching is easy for generic
   branches and hard at singular, near-tangent and multi-branch points, where
   every published method either misses a branch or loops. A missed branch makes
   a wrong body, not an error. The verifier (85) and Q3's typed errors are the
   defence; sizes could double.
2. **Topology and geometry disagree after tolerance.** Intersection curves are
   approximate; the vertex where they meet an edge is within tolerance, not
   exactly on both. Exact predicates (phase 2) settle orientation on stored
   coordinates, not on the true surface. Result bodies may pass `validate()` at
   the operands' tolerance yet fail the next boolean. Mitigation: per-entity
   tolerance (78), the growth cap (114), and a final `validate()` as
   postcondition (107).
3. **Non-transitive clustering** at imprint time (99): three imprints that chain
   within tolerance. Needs the typed error and the 100x guard band; the risk is
   how often real inputs hit it.
4. **Result assembly (Q4, 82, 107)** is a new operator family and the
   least-certain size. A wrong sew breaks the structure the Euler design is meant
   to protect.
5. **Coincident and tangent faces** (Q3) are normal in CAD input. Staging means
   early versions reject inputs users expect to work.
6. **Phases 2 to 4 are not done.** Several tasks above (74, 76, 77, 78, 80) fill
   holes in their plans. If those plans change, this brief changes.
7. **Review size.** 92, 93, 107, 112 will exceed 20 to 30 minutes unless split;
   plan.md's waiver of the limit for the alpha push may not apply to phase 5.
8. **Performance** of all-pairs patch hierarchies is not measured anywhere;
   no benchmark exists in the repo. Not a blocker for correctness, flagged so it
   isn't a surprise.

## 8. Deviations from design.md for the owner

- A new `intersect` crate (Q2).
- A `sew` operator beside the Euler operators (Q4).
- Per-entity tolerance implemented earlier than "Not implemented in phase 1"
  implies (Q5).
- Intersection curves stored as fitted splines with a recorded error (Q1); the
  design says "tolerant modeling", which this follows, but names no
  representation.

## 9. Unverified

Everything in section 3 (sources recalled, not opened). Every size. The claim
that `Edge` cannot hold a sub-range of a curve (read from `entities.rs`: one
`Arc<dyn Curve>`, no range). That MEV cannot split an edge (read from the
signatures in `euler.rs`, not exercised). The absence of a body transform and of
closest-point methods (grep of `crates/`, no hits).
