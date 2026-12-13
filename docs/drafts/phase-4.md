> Note (2026-12-12): phase 1 and phase 2 are done, phase 3 has tasks 21 and 23 done, and the STEP track has task 34 done. Statements below about open phase 2 tasks, or the face-sense choice being pending, are out of date: task 20 chose a per-face `same_sense` flag (`Face::same_sense`, `Body::set_face_sense`). See docs/STATUS.md.

# Planning brief: phase 4 (construction operations)

**Nothing here is approved.** docs/plan.md and docs/design.md are protected and
change only when the owner says so. plan.md says later phases are decomposed
only when the phase before is done, because sizes need the code that precedes
them. The owner asked for early planning, so this is a draft written against
phase 3's *task specs*, not its code. Snapshot: `gpullela/dev` at `5e2db7c`.
Phase 3 has tasks 21 and 23 done; `nurbs`, `fit` and `records` do not exist.
Phase 2 is done (tasks 15-20). Task numbers 38-62 below are
candidates; 1-37 exist.

Evidence marking: "code" means read in the tree; "spec" means read in plan.md;
"memory" means a citation or number recalled, not opened. No experiments were
run. Every paper below is from memory: open each before it goes in
decisions.md, as plan.md already requires for phase 3.

## 1. Goal and scope

**Goal.** Build surfaces and bodies from curves: loft/skin through sections,
sweep along a path, ruled surfaces, plus extrusion and revolution (the
special cases every sweep set includes). The validation case, from design.md:
a lofted free-form surface through spline sections, with G2 continuity, a
high-curvature region and a near-cusp (collapsed) edge.

**In.**
- Curve machinery phase 3 deferred: degree elevation, knot removal, reversal,
  exact `Line`/`Circle` to NURBS, compatible sections, corresponding points.
- Surface builders: ruled, extruded, revolved, skinned (with end-derivative
  constraints), swept.
- Body builders: faces from patches, planar caps, closed lofts/extrusions/
  revolutions/sweeps as validated bodies.
- The two owner decisions deferred here: collapsed-boundary representation
  and splitting at creases.

**Out.** Booleans, face-face intersection, trimming a face by another surface
(phase 5); a p-curve fitted at its edge's parameter (phase 5, plan.md);
lofting between boundaries of *existing* body faces (needs shared edges
across bodies: phase 5/6); non-planar cap filling (Q8); offset, shell, fillet;
tessellation (phase 7); feature-tree recording of operations (phase 6).

## 2. What phase 4 needs from earlier phases, and gaps

Needed and specified: knot vectors, curves, derivatives (task 24, 25), knot
insertion, split, restrict (26), surfaces and normals (27), isocurves, surface
knot insertion, records (28), G2 measure (29), fit solver, interpolation,
end-derivative constraints, shared knots (30-32), breaks list and undefined-
normal rule (21, done), shared checks (22). `Line2` already has an unnormalized
velocity (code), so an isocurve p-curve `Line2` can match its edge's
parameter: no gap there.

Gaps in phase 3's plan that would block or bend phase 4:

| # | Gap | Tasks | Effect |
|---|---|---|---|
| G1 | Fit is specified for 2D and 3D points. Skinning interpolates *rows of control points*, and rational sections need homogeneous 4D rows (Piegl & Tiller). 31 says "reusable on control-point rows" without saying the dimension | 30, 31 | Skinning (49) blocked unless 30's solver takes any number of right-hand-side columns and 31 exposes interpolation of N-dimensional rows. Ask the 30/31 author to make this explicit |
| G2 | Public read access to a surface's control net, weights and knots, and construction from a net, is not listed | 27 | Every builder needs it. Likely implied, but not specified |
| G3 | Surface-level reversal/orientation flip. Task 20 may choose "normal always points out", then a loft whose `S_u x S_v` points in must be flipped | 20, 27 | Task 39 here; blocks bodies if 20 picks no-flag |
| G4 | Exact `Line2`/`Circle2` to `NurbsCurve2` is absent. Planar caps and any edge on a NURBS face need p-curves that are splines | 25 | Task 38 covers it |
| G5 | G1 (tangent-plane) mismatch measure is absent; 29 measures normal curvature only | 29 | Task 44 |
| G6 | Closed-ness of a NURBS curve or surface (ends coincide within tolerance, and G1/G2 at the seam) is not specified. Parameters never wrap, so a closed loft has a seam | 24, 27 | Task 46/49 need a closure test. Put it on 27 or add to 44 |
| G7 | Rational skinning interpolates weights with a spline, which can go zero or negative, but task 24 forbids non-positive weights | 24, 31 | Task 49 must detect and error. Not a phase 3 defect, but the weight rule must be a hard error in construction |
| G8 | Phase 2 task 20 (how a face knows its outward side) is done: a per-face `same_sense` flag. Every cap and every reversed lateral face depends on it | 20 | Bodies (57-62) wait for 20 |
| G9 | No Euler operator changes genus (decisions.md PR #22 entry); KFMRH is parked "until the first construction needing genus above zero" (plan.md). A closed sweep of a closed profile is a torus | phase 1 | Task 56, only for closed sweeps |
| G10 | Degree elevation can pass the degree 25 cap | 24 | Elevation must fail at the cap; a boundary test |

Not a gap: `Edge` is distinct and p-curves live per halfedge (decisions.md PR
#4, #8), so seams from closed lofts work as a cylinder's does (task 13).

## 3. Research

Section numbers are from memory; verify against the text.

**Piegl and Tiller, The NURBS Book (2nd ed.)**
- Ch. 5: knot insertion and refinement, knot removal (error bound for a
  removable knot), degree elevation by Bézier decomposition then removal,
  degree reduction. Plan.md's phase 3 note already recommends this route.
- Ch. 7: exact rational circles and arcs, including splitting at 90 degrees
  (task 38). See also their "A menagerie of rational B-spline circles", IEEE
  CG&A 1989.
- Ch. 8: ruled surface, general cylinder (translational sweep), surface of
  revolution with exact rational arcs (tasks 47, 48).
- Ch. 9: global interpolation and parameter choice; knots by averaging.
- Ch. 10: skinned surfaces (compatibility by common degree and knot union,
  then interpolation across sections in the other direction), swept surfaces,
  swung surfaces, tangent-constrained skinning.

**Other.**
- Tiller, "Knot-removal algorithms for NURBS curves and surfaces", CAD 24(8),
  1992, and Eck and Hadenfeld, "Knot removal for B-spline curves", CAGD 12,
  1995: removal with a bound, task 40.
- Prautzsch, "Degree elevation of B-spline curves", CAGD 1, 1984: the
  alternative to decomposition (rejected unless Bézier route proves unstable).
- Boehm, "Inserting new knots into B-spline curves", CAD 12, 1980; Cohen,
  Lyche, Riesenfeld, "Discrete B-splines and subdivision techniques", 1980:
  refinement for compatibility.
- Woodward, "Skinning techniques for interactive B-spline surface
  interpolation", CAD 20(8), 1988; Piegl and Tiller, "Algorithms for approximate
  NURBS skinning", CAD 28, 1996: skinning, approximate variant (rejected for
  now: we interpolate).
- Sweep frames. Klok, "Two moving coordinate frames for sweeping along a 3D
  trajectory", CAGD 3, 1986 (Frenet's failure at inflections; rotation-
  minimizing frame). Bloomenthal, "Calculation of reference frames along a
  space curve", Graphics Gems I, 1990 (parallel transport). Wang, Juttler,
  Zheng, Joshi, "Computation of rotation minimizing frames", ACM TOG 27(1),
  2008 (the double-reflection method; fourth-order accurate; recommended).
- Continuity. Farin, Curves and Surfaces for CAGD (geometric continuity, G1/G2
  conditions between patches); Hoschek and Lasser, Fundamentals of CAGD
  (compatible sections, corresponding points, G1/G2 joins); DeRose,
  "Geometric continuity" (thesis, 1985).
- Corresponding points on closed sections: Piegl and Tiller Ch. 10 and Hoschek
  and Lasser; also reparameterization of a rational curve by a rational linear
  map (Mobius), which keeps the shape but changes weights. Listed so it is not
  rediscovered; not planned (risk R6).

**Prior art, rationale only, from public documentation (verify before
attribution; do not copy code or comments).** OpenCascade's loft API is
documented as making sections compatible by a common degree and knots, with a
"ruled" option and an option for a vertex as first or last section;
OpenCascade and others represent a collapsed side with a flagged degenerate
edge. Parasolid is described as splitting faces at G1 breaks. If these are
cited in decisions.md, restate in our words with attribution.

**Oracles that share no code with the implementation**
- Revolve a line parallel to the axis: must match `Cylinder` points. Revolve a
  semicircle: `|S| = R` to 1e-15 (sphere oracle from task 27).
- Sweep a profile along a circular path with a rotation-minimizing frame:
  must equal the revolution of that profile (48 is the oracle for 52).
- Rotation-minimizing frame along a helix: twist relative to Frenet is the
  integral of torsion, closed form.
- Ruled surface between two lines: bilinear, closed form.
- Skin through sections that are samples of a known surface: recovers it.
- Degree elevation and knot removal: the curve is unchanged at dense
  parameters, in tests only.
- Skin of identical-weight circle sections: weights stay constant (G7 check).

## 4. Owner questions, ordered by when they block work

**Q1. Collapsed boundary (drafts/phase-3.md Q2).** Blocks 54, 55, 48 (poles),
60. Examples: cone apex, sphere pole, a loft ending at a point.

| Option | For | Against |
|---|---|---|
| A. Flagged edge plus a zero-area face | Euler count works | A fake face every algorithm must skip |
| B. Flagged edge, no twin, outside the count | Closest to design.md's wording | Breaks "every halfedge has a twin" |
| **C. A marker at the loop corner holding the p-curve along the collapsed side** | Edges, twins and the count unchanged (re-checked: cone V=2, E=2, F=2 gives 0; sphere V=2, E=1, F=1 gives 0) | design.md says "degenerate edges carry an explicit flag", so it needs an edit |

Recommend C. Rejected: A and B. Cost to reverse: expensive; every loop walker
and `validate()` sees markers. design.md's wording changes (owner approval).
`Corner` in `crates/topology/src/euler.rs` is the natural place a marker
attaches (code).

**Q2. Split faces at creases (phase-3 Q4)?** Blocks 43, 59. Recommend yes:
no face or edge contains a tangent break; a loft whose sections have corners
makes one face per smooth segment, and a ruled multi-section loft one face per
section pair. Crease means a one-sided tangent angle above a stated angular
threshold, decided in task 43 with tests at it. Rejected: allowing creased
faces, which makes every face-curvature and offset algorithm handle breaks,
and mismatches the "caller splits corners" rule phase 3 chose. Cost to reverse:
expensive for saved bodies. Breaks listed by task 21 are C2 breaks; a crease
is the stricter G1 break, so 43 needs its own threshold.

**Q3. Where do builders live?** Blocks 45. `fit` depends on `nurbs`, so
skinning (which calls fit) cannot be in `nurbs`: that would be a cycle.
- **A (recommended).** Pure curve operations (38-44) in `nurbs`; surface
  builders (45-53) in a new crate `construct` over `nurbs`, `fit`; body
  builders (57-62) in the `kernel` crate design.md already lists
  ("geometry + topology together, loft/sweep"), over `construct` and
  `topology`.
- B. Surface builders in `fit`. Rejected: fit is documented as "only builds
  NURBS shapes"; sweeps and frames are not fitting.
- C. Everything in `kernel`. Rejected: geometry-only builders would then
  link topology, and cannot be tested without it.
Needs a design.md crate-layout edit. Cheap to reverse early, expensive once
saved data or callers exist (records are separate, so cheaper than usual).

**Q4. Analytic in, analytic out?** Blocks 47, 48. design.md says analytic
surfaces stay analytic. Extruding a `Line` gives a `Plane`, a `Circle`
a `Cylinder`; but `Sphere`, `Cone`, `Torus` do not exist, so revolutions have
no analytic target. Recommend: extrude/revolve return NURBS (exact rational)
always, and a later task recognizes analytic results; a plane/cylinder
shortcut is added only if the owner wants it now. Rejected: recognition now,
which needs surface types that do not exist and splits every builder into two
paths. Cheap to reverse.

**Q5. Are constructions exact or approximations, and what is promised?**
Blocks 52. Skinning interpolates sections exactly (given positive weights).
A sweep of a NURBS profile along a NURBS path with a rotating frame is not a
NURBS exactly, so it is an approximation to a stated tolerance. Recommend:
yes, approximation allowed in sweeps only, with a caller `FitTolerance`
(default: the linear tolerance times the guard band, decided in 52), end
sections interpolated exactly, and the stored surface, not the ideal sweep,
is what edges and caps are derived from. So topology stays exactly
consistent; only design intent differs by at most the tolerance. A tolerance
not met is an error (phase 3's rule). Rejected: approximating loft sections
(P&T 1996), which loses the "passes through every section" property callers
expect.

**Q6. Who decides correspondence between sections?** Blocks 46. Recommend:
the caller supplies sections as ordered wires with the same number of
segments; the kernel makes degrees and knots compatible, aligns the start of
closed sections by minimal twist and flips orientation consistently, and
fails with a named error on mismatched segment counts. Rejected: guessing
segment correspondence (needs a threshold nobody chose; same reason phase 3
rejected automatic corner detection). Cheap to reverse (options added later).

**Q7. Default sweep frame.** Blocks 51. Options: Frenet; rotation-minimizing
(double reflection); fixed direction (extrusion). Recommend rotation-
minimizing by default plus fixed direction, with Frenet available but not
default: Frenet is undefined at inflections and flips. Rejected as default:
Frenet. Cheap to reverse.

**Q8. Which bodies, with which caps?** Blocks 58-61. Recommend: outputs are
closed solids with planar caps (planarity checked within the linear
tolerance), or open shells ("sheet"), and non-planar closed profiles are an
error. Rejected: a general cap-filling surface now (Coons or Gordon patches
need their own validation and phase 4's cases don't need them). Sheets need
`OPEN_SHELL`, but design.md defines a shell as closed (the phase-3 brief says
the same); the owner must say whether a sheet body is allowed before 59-61
can produce one. Recommend allowing it, since STEP export already handles
open shells (task 35).

Not asked: task 20's face-sense choice (G8) is made, a per-face flag.

## 5. Candidate tasks

Each is aimed at a 20-30 minute review, 300-600 lines with tests. Waves follow
plan.md's "How phases 2 and 3 run": parallel when dependencies are merged,
bundles allowed, a breaker pass after a wave attacks it before dependents
start. Boundary tests are named per task.

### `nurbs`

- [ ] **38. Exact conics to NURBS.** `Line`, `Circle` (any domain up to a
  turn) and `Line2`, `Circle2` to `NurbsCurve`/`NurbsCurve2`, split into arcs
  of at most 90 degrees (P&T Ch. 7), weights `cos(half-angle)`. Keeps the
  edge parameter (angle, or line's `t`) so p-curves stay in step. Tests:
  point and derivative match to 1e-14 against the analytic shape; domain of
  exactly pi/2 gives one arc, `pi/2 + 1 ulp` two; a full turn at `TAU`
  accepted; radius at linear tolerance accepted. _Dep: 25._
- [ ] **39. Reversal and orientation flip.** Curve, 2D curve and surface
  (flip u, flip v, swap). Domain is kept: `C_rev(t) = C(a + b - t)`. Tests:
  the identity above; normal flips sign for a flip, and `S_u x S_v` for a
  swap; derivatives with sign. _Dep: 27._
- [ ] **40. Knot removal.** Remove a knot up to a stated multiplicity if the
  removal error is within a bound (Tiller 1992); return how many removals
  succeeded and the bound used. Tests: removing a knot that was just inserted
  succeeds; a knot that matters is refused; error bound at, just under and
  just over the caller's limit; works on rational curves and 2D curves.
  _Dep: 26._ _Size uncertain: numerics of the bound; may split rational._
- [ ] **41. Degree elevation.** Curve and 2D curve, by decomposition into
  Bézier pieces, elevating each, then knot removal (40). Result keeps the
  continuity: each interior knot's multiplicity rises by one. Tests: shape
  unchanged at dense parameters; knot vector of the result is as stated;
  degree 24 to 25 accepted, 25 to 26 an error (G10); rational and degree-1
  inputs. _Dep: 26, 40._
- [ ] **42. Join and re-seam.** Join two curves end to start (G0 within the
  linear tolerance, at and just over), and move the start of a closed curve:
  split at a parameter and rejoin swapped. Tests: parameters map piecewise;
  the join at tolerance accepted and one ulp-scaled step over rejected; a
  start moved to an existing knot and to a new one. _Dep: 26, 40._
- [ ] **43. Crease detection.** Parameters where a curve's one-sided tangents
  differ by more than an angular threshold, and, for a surface, creases of
  its u- and v-isocurves. Distinct from task 21's C2 break list. Tests: a
  kink at exactly the threshold, just under and just over (`<` vs `<=`
  stated); a C1-but-not-C2 knot is not a crease; a cusp (zero tangent, uses
  21's one-sided limits). _Dep: 21, 25, 27._
- [ ] **44. Continuity across a boundary: G0 and G1.** Maximum position gap
  and maximum normal angle along a shared boundary, next to 29's G2 measure,
  with the closure test (G6) for a surface's seam. Tests: two halves of a
  sphere; a sphere against a cylinder (known angle); a gap exactly at the
  tolerance. _Dep: 29._

### `construct` (new crate, per Q3)

- [ ] **45. Crate and section compatibility.** Make several curves compatible:
  common degree (41), union of knots after mapping to one domain, with a
  stated rule for knots equal within a relative tolerance (they are merged;
  otherwise near-duplicate knots wreck conditioning). Decision, recorded with
  the rejected alternative of exact comparison only. Tests: knots differing by
  1 ulp merge; by the threshold, just under and just over; mixed open and
  closed inputs error; shape of each curve unchanged. _Dep: 41._
- [ ] **46. Section correspondence.** Per Q6: check segment counts, make
  orientation consistent, align the start of closed sections by minimal twist
  over sampled points (42). Tests: a rotated copy of a circle aligns back; a
  mirrored section is flipped; mismatched counts are a named error; two
  sections with equal twist cost break ties deterministically. _Dep: 42, 45._
- [ ] **47. Ruled and extruded surfaces.** P&T Ch. 8: linear in v between two
  compatible curves; extrusion along a vector. Tests: bilinear closed form;
  boundary isocurves equal the inputs; an extrusion distance at the linear
  tolerance accepted, below rejected; a direction in the profile's plane gives
  an undefined normal reported by 21's rule; a curve against a point gives a
  collapsed side. _Dep: 45, 27._
- [ ] **48. Surface of revolution.** Exact rational, any profile, angle up to
  a turn (at `TAU` accepted, over rejected; magnitude bound as in PR #44).
  Tests: line to `Cylinder` points; semicircle to a sphere, `|S| = R` to
  1e-15; a profile point on the axis within tolerance is a pole; a profile on
  the axis is an error. _Dep: 38, 45, 27._ _The u/v parameter choice must match
  `Cylinder` (u is the angle); decision recorded._
- [ ] **49. Skinning.** Interpolate compatible sections across v in
  homogeneous space (P&T Ch. 10): section parameters by averaged chord length,
  knots by averaging, degree `min(3, n - 1)` by default. Errors on any
  non-positive result weight (G7), not clamping. Tests: sections of a known
  surface recover it; every section isocurve matches at 1e-12; two, three, and
  four sections (`n = degree + 1` boundary); identical-weight circles keep
  constant weights; weights 1 and 1e4 that interpolate negative give the
  error. _Dep: 31, 45, 46._ _Size uncertain: depends on G1._
- [ ] **50. Skinning with end constraints.** Prescribed v-tangents and
  curvature at the first and last section (31's end constraints on rows), and
  a helper to take them from a neighbouring surface for G1/G2 across the
  boundary. Tests: `S_v` at the ends exact within 1e-10; G1 and G2 mismatch
  against a neighbour (29, 44) under stated bounds; a tangent of length zero
  rejected. _Dep: 49, 44._
- [ ] **51. Sweep frames.** Frame field along a path: rotation-minimizing by
  double reflection (Wang et al. 2008), Frenet, and fixed direction. Tests:
  circle path gives exact rotation; helix twist equals the torsion integral;
  Frenet on an inflection reports its failure; the step count at which error
  drops by 16x (fourth order). _Dep: 25, 45._
- [ ] **52. Sweep to a tolerance.** Place the profile with the frames at
  sample parameters, skin (49), and add samples where the midpoint error to
  the ideal placement exceeds the caller's `FitTolerance`; stop at a budget or
  on stalling; unmet tolerance is an error (Q5). End sections are exact.
  Tests: circle path equals task 48's revolution within the tolerance;
  straight path is exact; tolerance exactly met, just under and just over;
  the budget boundary. _Dep: 49, 51, 48, 32._ _Size uncertain: adaptive loop._
- [ ] **53. Sweep along a creased path (stretch).** A path with G1 breaks
  (task 43) gives one face per smooth segment with a mitred section on the
  bisector plane between them, so adjacent faces share an exact edge. Tests:
  a polyline path of 2 and 3 segments; a corner of angle just under and just
  over the crease threshold; a reversal (180 degrees) is an error. _Dep: 43,
  52._

### `topology`

- [ ] **54. Collapsed boundary: structure and `validate()`.** Per Q1 (shape
  depends on the answer). Marker on a loop corner holding a 2D curve;
  `validate()` checks the p-curve chain stays continuous through markers, the
  marker's 3D point equals its vertex within tolerance, and the Euler count.
  Tests: hand-built cone and sphere faces valid; a marker whose p-curve
  doesn't join its neighbours invalid; a marker at exactly the tolerance
  distance from its vertex, under and over. _Dep: phase 1, Q1._ _Size
  uncertain: touches every loop walker._
- [ ] **55. Collapsed boundary: operator and records.** An Euler operator (or
  an extension of MEV/MEF) that makes a marker and its inverse; JSON records
  round-trip; stable IDs for markers decided here. Tests: Euler-Poincare
  after every call; round-trip of the cone and sphere bodies. _Dep: 54._
- [ ] **56. KFMRH (stretch).** Kill-face-make-ring-hole and inverse, for
  genus above zero (G9). Tests: a torus from a quad ring has `V - E + F = 0`;
  Euler-Poincare after each call and `validate()`. _Dep: 9, 10._

### `kernel` (new crate, per Q3)

- [ ] **57. Crate and faces from patches.** A face on a NURBS patch with its
  four isocurve edges, their `Line2` p-curves (matching the edge parameter),
  and a seam when the patch is closed in u; built through Euler operators.
  Tests: `validate()`; p-curve to 3D consistency within tolerance for every
  edge including both sides of a seam; JSON round-trip. _Dep: 20, 28, 44._
- [ ] **58. Planar cap from a closed planar wire.** Fit a plane to a closed
  wire's points, check planarity within the linear tolerance (at, just under,
  just over), build the `Plane` face with `NurbsCurve2` p-curves (38) and the
  outward orientation task 20 decides; holes as inner loops (via KEMH).
  Tests: a rectangle, a circle, a face with a hole; a wire 1.01x tolerance
  off the plane rejected; clockwise input reversed (39). _Dep: 38, 39, 57._
- [ ] **59. Loft body.** Sections to lateral faces (one per smooth segment,
  Q2) plus two caps, or an open shell if Q8 allows. Shared rails between
  neighbouring faces agree within tolerance (they come from the same section
  points, parameters and end conditions, so should match). Tests: a loft of
  three squares; of circles (seam); of two sections as a ruled loft;
  `validate()`; JSON round-trip; Euler-Poincare. _Dep: 49, 43, 57, 58._
- [ ] **60. Extrude and revolve bodies.** Closed solids from a closed planar
  profile, and revolution (full turn: seam; partial turn: two caps; touching
  the axis: collapsed boundaries). Tests: a box by extrusion equals task 12's
  box in counts; a cylinder equals 13's; a sphere by revolution has the right
  counts and `validate()`. _Dep: 47, 48, 55, 57, 58._
- [ ] **61. Sweep body.** Open path to a solid or sheet; closed path (genus 1)
  if 56 is done. Tests: circular path of a rectangle against 60; a helix
  sweep valid; holonomy of a closed path in space reported as an error unless
  the twist is spread, recorded as a decision. _Dep: 52, 57, 58, 56._
- [ ] **62. Acceptance corpus and validation case.** The design's target: a
  loft through spline sections with G2 neighbours and a near-cusp collapsed
  end; plus a corpus of hard inputs (near-duplicate knots, nearly coincident
  sections, sections one tolerance apart, a profile exactly on the axis),
  recorded with current answers as in 14b and 33. _Dep: 50, 59, 60, 61._

### Waves

| Wave | Tasks | Needs |
|---|---|---|
| 1 | 38, 39, 40, 43, 44, 54, 56 | phase 3: 25-29, 31; Q1 for 54 |
| 2 | 41, 42, 55, 57 | 40; 54; phase 2: 20 |
| 3 | 45, 58 | 41, 42; 38, 39, 57 |
| 4 | 46, 47, 48, 51 | 42, 45; 45; 38, 45; 45 |
| 5 | 49, 60 | 31, 46; 47, 48, 55, 58 |
| 6 | 50, 52, 59 | 49, 44; 49, 51, 48; 49, 43, 58 |
| 7 | 53, 61 | 52, 43; 52, 56 |
| 8 | 62 | 50, 59, 60, 61 |

A breaker pass follows waves 2 (topology and removal), 5 and 6. Three open PRs
at a time still binds, so eight waves are a lower bound on calendar time.
Wave 1 is the widest: 7 tasks queued behind a limit of 3.

## 6. Risks and what makes a task grow

Sizes least certain, because phase 3 code does not exist: 40, 41 (numerics,
rational removal), 49 (needs 31's solver shape, G1), 52 (adaptive loop; stall
rule), 54-55 (touch every loop walker and `validate()`), 59, 61, 62. Sizes
that depend on phase 3 shapes more weakly: 38, 39, 43, 44, 47, 48.

- **R1. Non-positive weights from rational skinning (G7).** The result can
  leave the weights rule of task 24. Tests will need unusual weight ratios;
  the fix is an error, not clamping. If callers need such lofts, the answer is
  a policy decision, not code.
- **R2. Knot proximity.** Merging knots by a relative tolerance (45) is a new
  threshold; a bad choice either merges real knots or leaves ulp-spaced ones
  that make the system singular. Grows 45 into a decision with a corpus.
- **R3. Conditioning of high-degree compatible sections.** Elevating to the
  degree 25 cap and many sections makes banded systems wide. Cap the section
  count? Unknown until 31 exists.
- **R4. Holonomy on closed sweeps.** A rotation-minimizing frame does not
  return to its start on a closed space curve; spreading the twist changes
  the shape. Task 61 grows if the owner wants closed 3D paths.
- **R5. Topology refactor from Q1.** Option C touches every loop traversal
  and `validate()`; if it needs the face-walk APIs reshaped, split 54 into
  data model and `validate()`, as 14a/14b were.
- **R6. Correspondence beyond start-point alignment.** Sections with the same
  shape but different parameter speed (a circle's standard parameterization
  versus an elliptical one) twist the loft. Fixing needs a rational
  reparameterization (Mobius), which is out of the plan; each such case is a
  hard-corpus entry in 62.
- **R7. Surface of revolution parameters.** u-as-angle matching `Cylinder`
  versus u-as-profile parameter affects orientation and records; settle in 48
  before any p-curve is written.
- **R8. Phase 2 task 20 and the face-sense choice** can force a flipped
  surface (39) or add a flag to every builder; bodies 57-62 are sized for
  either, but 58 changes most.
- **R9. Surface record growth.** Construction results save as NURBS records
  with no history; recording the operation is phase 6, so users cannot
  regenerate lofts from their sections after load.
- **R10. Three-PR limit.** Wave 1 has seven tasks. Bundle 40 + 41 or 38 + 39
  if review time allows (the owner has done this for phase 3).

## 7. Deviations from design.md for the owner

1. Collapsed boundaries by a loop marker, not a flagged edge (Q1).
2. New crates `construct` and `kernel` (Q3): a crate-layout edit.
3. Sheet bodies, if allowed, contradict "a shell is closed" (Q8).
4. Sweeps are approximations with a stated tolerance, where design.md says
   nothing (Q5).
5. Analytic recognition postponed, where design.md says analytic stays analytic
   (Q4).
