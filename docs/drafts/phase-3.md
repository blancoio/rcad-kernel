> Note (2026-12-12): phase 1 and phase 2 are done, and in phase 3 tasks 21 to 25, 23a and 30 are done and task 26 is half done (knot insertion is merged; splitting, restricting and unclamped input are not). The snapshot below, and its Q1 (which chose a two-valued field on `Face`: now `Face::same_sense`), are from before that. See docs/STATUS.md.

# Planning brief: phase 3 (NURBS and fitting)

> **Decomposed on 2026-12-12** into tasks 21-33 in [plan.md](../plan.md). Kept
> for its research and owner questions. Where they differ, plan.md and
> design.md hold. Its task numbers below are the old candidate numbering.

Written for a capable model (Opus-equivalent or better) that will research and
decompose phase 3 without having seen the discussions behind this file. It holds
the goal, the constraints, what is already known, what to find out, and a
candidate task list to challenge.

Nothing here is approved. `docs/plan.md` and `docs/design.md` are protected and
change only when the owner says so.

Snapshot: 2026-12-11, commit `ec4ff63` on `gpullela/dev`, with phase 1 at 9 of
15 tasks. Check anything about the code against the current tree first.

## 1. Your job

**Goal.** Turn "Phase 3 — NURBS" in `docs/plan.md` into tasks that can each be
implemented, tested and reviewed on their own.

**In scope.** Two new crates:

- `nurbs`: B-spline and NURBS curves and surfaces, knot operations, evaluation.
- `fit`: interpolation and least-squares approximation of point data.

**Out of scope.** Lofts and sweeps (phase 4), intersections (phase 5). Phase 3
must still provide what they need. The target the design names is a lofted
free-form surface through spline sections, with curvature (G2) continuity and a
near-cusp edge.

**Deliver:**

1. A task list in the format of `docs/plan.md`: number, crate, what is built,
   what tests prove it, any decision it must make, dependencies.
2. For each decision: the options, your recommendation, what is rejected and
   why, and whether it is cheap or expensive to reverse.
3. Questions only the owner can answer, ordered by when they block work.
4. Corrections to this brief where your research disagrees, with evidence.

Plan only. Write no kernel code. Small throwaway experiments outside the
repository are fine, and are the best way to settle a numeric claim.

**Read first, in this order:** `CLAUDE.md`, `docs/STATUS.md`, `docs/plan.md`,
`docs/design.md`, `docs/decisions.md`, then the source files in section 3.

## 2. Constraints

- **Review time is the bottleneck.** Every task must fit a 20-30 minute review.
  For scale, lines added by past PRs, with tests and docs: stable IDs 412,
  2D curves 643, circle and cylinder 676, arenas 811, first Euler operators 858.
  Aim for 300-600, less where the mathematics is dense.
- **Settle expensive choices early; leave cheap ones.** A choice is expensive
  if stored data or many callers will depend on it.
- **Tests come first** and go through the public API. Every task needs an oracle
  that does not share code with the implementation.
- **Prior art is for rationale only.** Never copy or adapt code or comments from
  another CAD kernel. Use papers and books for algorithms.
- **Almost no dependencies.** Permissive licences only, and prefer our own code
  for anything small.
- **Errors, not panics.** Public functions return `Result`. The kernel is used
  over FFI and has no global mutable state.
- **Units and size.** Millimetres, linear tolerance `1e-5`, angular `1e-11`,
  models up to about 1 km. An `f64` at 1 km resolves about `1e-10` mm.

## 3. What exists

| Where | What it means for phase 3 |
|---|---|
| `crates/geometry/src/curve.rs`, `surface.rs`, `curve2.rs` | The traits to implement: `Curve`, `Surface`, `Curve2`. All are used as `dyn` |
| `crates/geometry/src/derivatives.rs` | Derivative containers. Order is capped at 16, and order 2 must always be supported |
| `crates/geometry/src/parameter_range.rs` | Domains are finite and closed. Checks are exact, and callers clamp |
| `crates/geometry/src/vector.rs`, `parameter_space.rs` | Separate 3D and 2D point and vector types |
| `crates/geometry/tests/shapes/contract.rs` | Checks every shape must pass, using finite differences |
| `crates/topology/src/entities.rs` | `Edge` holds an `Arc<dyn Curve>`, `Face` an `Arc<dyn Surface>`, `HalfEdge` a p-curve |
| `crates/numeric/src/tolerance.rs` | The modelling tolerance |

Settled decisions that bind phase 3 (reasons are in `docs/decisions.md`):

- A p-curve shares its edge curve's parameter: equal domains, and
  `S(p(t)) = C(t)` within tolerance at every `t`. Rescaling a knot vector
  therefore breaks any p-curve attached to that edge.
- Parameters never wrap. A closed shape has an ordinary domain and a seam.
- `Surface::normal` follows `S_u × S_v`. Which side is solid is the face's
  concern.
- Analytic shapes stay distinct types and are not replaced by NURBS.

## 4. Findings

### Checked against the code or by experiment

| Finding | How it was checked | Consequence |
|---|---|---|
| The contract checks fail correct splines | At a knot where `C'''` jumps by 1, a central difference with step `1e-5` misses `C''` by `2.5e-6`; the limit is `1e-6`. A jump of 1000 gives `2.5e-3` | Task 6c |
| Concrete shapes can't be recovered from `dyn Curve` or `dyn Surface` | No downcasting in any crate, and the shapes have no read accessors of their own | Task 6d; blocks JSON in task 11 |
| `Face` does not record its solid side | Fields are `shell`, `outer`, `inner`, `surface` | Task 8a |
| An explicit edge at a collapsed boundary breaks the Euler count | A cone with V=2, E=2, F=2, S=1 gives 0. One more edge gives -1. A zero-area face as well gives 0 | Task 8b |
| Computed p-curve ends can leave the surface's domain | A line mapping `[9.9, 13.1]` to `[0, 1]` ends at `1.0000000000000004`. In 100,000 random cases 11% overshot | Task 10a |
| `Tolerance` helpers take values that are already computed | Signatures of `is_zero`, `eq_within`, `is_parallel` | Exact predicates can't be added behind them, so tasks 15 and 16 need rewording |
| No task creates the `f64` orientation predicates the design lists for phase 1 | Compared `docs/design.md`, "Crate layout", with the plan | Task 9a |
| A negative weight takes a curve outside its control points | Quadratic with points 0, 1, 0 and weights 1, -0.3, 1 reaches -0.43 | Require positive weights, or bounding boxes are wrong |

### Believed, not checked

- All size estimates in sections 7 and 8. No NURBS code exists to measure.
- `fit` needs basis function values but no basis derivatives. Prescribed end
  derivatives (task 35) are the case most likely to disprove this.
- Nothing in `nurbs` or `fit` needs phase 2 or `topology`.
- A solver that uses the matrix's banded shape is short enough to write
  ourselves and accurate enough for dense data.
- Evaluating about a local origin is worth its cost for models far from the
  world origin.

## 5. What to research

Answer each with evidence: a source you opened, or an experiment. Say which.

1. **Degree elevation.** Which published algorithm is the simplest to review
   while being accurate enough? Is elevation needed in phase 3, or only once
   phase 4 makes loft sections compatible?
2. **Derivatives of rational curves and surfaces.** Confirm that the quotient
   rule stays accurate at order 2 with uneven weights. Should orders above 2 be
   supported up to the cap of 16 or rejected?
3. **Fitting to a tolerance.** How should knots be added, when should the search
   give up, and how is the true maximum error bounded rather than only measured
   at the input points?
4. **Parameterization.** Compare chord-length and centripetal on uneven spacing
   and near-cusps. Which should each task offer?
5. **Solver.** Compare QR on the banded system with normal equations, by
   measured error on dense and on nearly singular data. What happens when a
   knot span holds no data?
6. **G2 for lofts.** Does fitting several curves on shared knots give what a
   loft needs? What else must phase 3 expose?
7. **Near-cusps.** When is a normal undefined rather than poorly conditioned?
   Propose the relative test for task 6b and show it on an example.
8. **Other kernels' choices.** What do the documentation, design notes and issue
   threads of OpenCascade, `truck` and others say about periodic splines,
   weight storage and fit failures? Take rationale only.

Starting sources. These were listed from memory, so confirm each before citing:

- Piegl and Tiller, *The NURBS Book*: basis functions, rational derivatives,
  knot insertion, degree elevation, and the chapter on fitting.
- de Boor, *A Practical Guide to Splines*: evaluation and least squares.
- Dierckx, *Curve and Surface Fitting with Splines*: choosing knots, and banded
  solvers.
- Lee, "Choosing nodes in parametric curve interpolation" (1989): centripetal
  parameters.
- Schoenberg and Whitney's condition: when a spline fit has a unique solution.
- Golub and Van Loan, *Matrix Computations*: Givens QR.

## 6. Questions for the owner

Do not settle these yourself. Improve the options if you can.

**Q1. How does a face record which side is solid?** Needed before task 9, since
every operator that makes a face is affected. Expensive to reverse.

| Option | For | Against |
|---|---|---|
| **A. A two-valued field on `Face`** (recommended) | `validate()` can check loop winding against it | One more argument to every operator that makes a face, including `make_vertex_face_shell` |
| B. Derive it from loop winding in (u, v) | No new data | Nothing independent to check, and no answer for a face whose loop is a lone vertex |
| C. Require every surface's normal to point outward | No field | Needs a reversed form of every surface, and two faces can't share one surface from opposite sides |

**Q2. How is a collapsed boundary represented?** Examples are a cone's apex and
a sphere's pole. Decide before task 10; implement before phase 4.

| Option | For | Against |
|---|---|---|
| A. Flagged edge plus a zero-area face | The Euler count works | A fake face every algorithm must skip |
| B. Flagged edge with no twin, left out of the count | Closest to the design's wording | Breaks "every halfedge has a twin" |
| **C. A marker at the loop corner, holding the p-curve along the collapsed side** (recommended) | Edges, twins and the count are unchanged | Deviates from "degenerate edges carry an explicit flag", so the design needs an edit |

**Q3. When can phase 3 start?** The design says NURBS can likely start alongside
phase 2. The plan says to decompose a phase only when the one before it is done.
Recommended: after task 14, without waiting for phase 2, with sizes rechecked
then.

**Q4. Are faces and edges always split at creases?** Recommended: yes, so no
edge or face in a body has a sharp bend inside it. Spline types may still
represent one.

**Q5. Is a degree limit acceptable?** Recommended: reject degrees above 25.
Deviates from "arbitrary degree" in the design. Cheap to raise.

**Q6. Does "de Boor rather than direct basis evaluation" cover everything?**
Recommended: only point evaluation, because least squares needs the basis
values. The design's wording would need to allow that.

## 7. Candidate work before phase 3

Numbered by where each fits in the current plan. Sizes are not estimated.

- **6b. `geometry`: creases and undefined normals.** Document that shapes are
  continuous, and that `derivatives` at a break is taken from the right, except
  at the domain's end. Add default trait methods for derivatives from a chosen
  side and for listing parameters where a shape is not twice differentiable. One
  shared, relative rule for an undefined normal. _Depends on: 5, 6a._
- **6c. Shared trait checks that work for splines.** Move them to an unpublished
  test-support crate, scale steps and limits to the shape, and check each smooth
  piece separately. Changes existing tests, so it needs an entry in
  `docs/test-changes.md`, which does not exist yet. _Depends on: 6b._
- **6d. `geometry`: recover concrete shapes.** Read accessors, and a way back
  from the trait objects. A closed enum in `geometry` can't include NURBS,
  because `nurbs` depends on `geometry`. _Depends on: 5, 6a. Needed by: 11._
- **8a. `topology`: record a face's solid side.** _Depends on: 8, Q1. Needed
  by: 9._
- **8b. Decide how collapsed boundaries are represented.** Decision only.
  _Depends on: Q2. Needed by: 10._
- **9a. `numeric`: `f64` orientation predicates.** `orient2d` and `orient3d`.
  _Depends on: 2. Needed by: 10._
- **10a. `topology`: validate geometry against structure.** Curve ends meet
  their vertices, and p-curves match their edge's domain and path. Includes one
  shared helper for clamping rounding at a domain's end. _Depends on: 10._

## 8. Candidate phase 3 tasks

Challenge this list. Sizes are guesses that include tests. Tasks marked † are
likely to exceed one review and need a proposed split.

### `nurbs` (about 5,400 lines)

| # | Task | Lines | Depends on | Main proof |
|---|---|---|---|---|
| 18 | Crate and `KnotVector`: validation, span lookup, multiplicity | 400 | 14 | Parameters at, just below and just above each knot |
| 19 | `NurbsCurve`: construction, de Boor evaluation | 500 | 18 | Exact arc; polynomials in closed form |
| 20 | `NurbsCurve`: derivatives, `impl Curve` | 450 | 6b, 6c, 19 | Arc derivatives (below); shared checks |
| 21 | Basis function values | 300 | 18 | Sum to 1; agree with task 19 |
| 22 | `NurbsCurve2` for p-curves | 350 | 20 | Same as 3D with one coordinate fixed |
| 23 | Curve knot insertion | 450 | 20 | Shape and derivatives unchanged |
| 24 | Split and restrict; accept unclamped input | 400 | 22, 23 | Pieces match the original at equal parameters |
| 25 | Curve degree elevation † | 550 | 23 | Shape and continuity unchanged |
| 26 | `NurbsSurface`: construction, evaluation | 450 | 19 | Exact cylinder patch |
| 27 | `NurbsSurface`: derivatives, normal, `impl Surface` † | 600 | 6b, 6c, 20, 26 | Shared checks; a collapsed side |
| 28 | Curves at constant u or v | 250 | 20, 27 | Equal to the surface along the line |
| 29 | Surface knot insertion and degree elevation | 450 | 23, 25, 27 | Shape unchanged |
| 30 | JSON round-trip | 250 | 11, 22, 27 | Bit-identical knots, points and weights |

### `fit` (about 4,750 lines)

| # | Task | Lines | Depends on | Main proof |
|---|---|---|---|---|
| 31 | Crate, `FitTolerance`, `Parameters` | 400 | 18 | Chord-length and centripetal on hand-worked points |
| 32 | Banded least-squares solver | 450 | 31 | Known solutions; nearly singular systems are reported |
| 33 | Least-squares curve, given knots and parameters, 2D and 3D † | 650 | 21, 22, 32 | Recovers a known spline from its samples |
| 34 | Curve interpolation | 400 | 33 | Passes through every point |
| 35 | Prescribed end derivatives | 450 | 34 | Exact end tangent and curvature |
| 36 | Curve approximation to a tolerance † | 650 | 33 | Error checked between input points |
| 37 | Several curves on shared knots, for lofts | 400 | 36 | Each curve within tolerance |
| 38 | Surface from a grid of points, given knots † | 600 | 27, 33 | Recovers a known surface |
| 39 | Surface approximation to a tolerance | 400 | 36, 38 | Error checked between grid points |
| 40 | Hard-input corpus | 350 | 35, 37, 39 | Uneven spacing, near-duplicates, near-cusps |

### An exact oracle for rational curves

A quadratic with weights `1, cos(φ/2), 1` traces a unit arc of angle `φ < π`
from `(1, 0)`. Treat the plane as complex numbers, with `t` in `[0, 1]`:

```text
c = e^(iφ/2) − 1        z(t) = 1 + c·t        C(t) = z / z̄
C⁽ᵏ⁾(t) = (1 − c/c̄) · (−1)ᵏ · k! · c̄ᵏ / z̄ᵏ⁺¹      for k ≥ 1
```

It gives every derivative in closed form, independent of the spline code.

### Left to later phases

- **Phase 4:** knot removal, curve reversal, making loft sections compatible,
  exact `Line` and `Circle` to NURBS, per-edge tolerance. Lofts should yield a
  surface or a closed solid, since a shell is defined as closed.
- **Phase 5:** fitting a p-curve at its edge's parameter (about 500 lines).

## 9. Candidate design choices

The first six belong to `nurbs`, the rest to `fit`. All are expensive to
reverse, so test each before accepting it.

| Choice | Recommended | Rejected, and why |
|---|---|---|
| Control points | Positions and weights stored as a pair | Pre-multiplied points: positions can't be read back exactly |
| Weights | Strictly positive | Any sign: breaks bounding boxes (section 4) |
| Knots | Flat list, compared exactly, never rescaled, interior multiplicity at most the degree | Rescaling to [0, 1]: breaks p-curves' shared parameter |
| End form | Clamped only; other forms converted on input | A periodic type: parameters never wrap here |
| Trimming | Restrict by inserting knots | A separate domain field: the ends stop being control points, which fitting relies on |
| 2D and 3D | Separate public types over a private shared core | One public generic type: lets a parameter-space curve pass for a model-space one |
| Fit tolerance | Its own type | Reusing `Tolerance`: fit error and coincidence are different concerns |
| Parameterization | Chosen by the caller; in 2D, given and never moved | Moving parameters to improve the fit: breaks p-curves' shared parameter |
| Tolerance not met | An error | A result with a flag: callers can ignore it |
| Corners in data | The caller splits there | Automatic detection: needs a threshold nobody chose |

## 10. Before you hand over

- Every task names its tests and an independent oracle, and fits one review.
- Every dependency exists, and there are no cycles.
- Every requirement in the design's "NURBS and free-form surfaces" section maps
  to a task or to a named later phase.
- Every claim is marked as opened source, experiment or judgement.
- Every deviation from `docs/design.md` is listed for the owner.

## 11. Using this for other phases

Sections 1, 2, 5 and 10 are the reusable frame. For another phase, replace the
goal and research questions, rebuild sections 3 and 4 from the code at that
time, and carry over the items listed under "Left to later phases". Wait until
the code the phase builds on exists, or treat sizes as guesses.
