# Validation

What `validate()` and `validate_structure()` check, each fault, and the loop-winding rule.

**Status: first draft.**

Code: `crates/topology/src/validate.rs`. Tests: `crates/topology/tests/validate.rs`,
`crates/topology/tests/winding.rs`, and inline tests in `validate.rs` that
build malformed bodies only this crate can build.

## Two entry points

- `Body::validate_structure(tolerance)` runs the structural checks below
  (handles, owners, loops, edges, Euler-Poincare, fans, connectedness, finite
  positions, coincidence). It is for a body part-built with the Euler
  operators, which can have faces with spurs and p-curves belonging to
  another face, so no winding to judge.
- `Body::validate(tolerance)` runs `validate_structure` and then the winding
  check. It is the check for a finished body.

Both return `Result<(), ValidationError>` and report the **first** fault, not
a list, because one broken link would otherwise show up as many faults
(decisions.md, PR #25). `ValidationError` is `{ fault: Fault, entity: Entity }`
where `Entity` is a kind and a handle, not a stable ID, since an ID does not
say what kind of entity it names (PR #25). When two entities disagree, either
may be the wrong one; `entity` is where the fault was noticed.

`validate_structure` is the old `validate()`; the winding check was added in
task 20 (decisions.md, PR #72 and PR #73) and split off so that part-built
bodies and `Body::from_record` keep working. Rejected there: making
`validate()` silently skip loops it cannot judge, which would let a finished
body with a spur pass without a word.

This is defence in depth. The Euler operators already keep the structure
sound (design.md, Topology construction; [chapter 04](04-topology.md)).
`validate()` also does **not** check geometry: not that curves and p-curves
meet their vertices, not that edges lie on their faces' surfaces, not that
p-curves cross (decisions.md, PR #14 edit; usage.md, Checking a body). Where
that check should live is open.

## Structure checks

`validate_structure` runs these in this order "because each check relies on
those before it" (the code's own comment), so a later check may assume the
earlier ones passed.

1. **`check_handles`.** Every link in every entity (outgoing, origin, twin,
   next, prev, edge, parent loop, face, shell, faces of a shell, loops of a
   face) resolves to a live entity: otherwise `DanglingHandle`, at the entity
   holding the bad link.
2. **`check_owners`.** Each face is listed by exactly one shell, and that shell
   is its `shell`; each loop by exactly one face, which is its `face`; nothing
   is unowned: `OwnerMismatch`.
3. **`check_loops`.** Walking `next` from each loop's halfedge visits halfedges
   whose `parent_loop` is that loop, each once, and returns to the start; every
   halfedge is in some loop and its `next`'s `prev` is itself:
   `LoopNotClosed`. A vertex has an outgoing halfedge exactly when it is not
   the lone vertex of a loop, and no vertex is the lone vertex of two loops:
   `VertexMismatch`.
4. **`check_edges`.** Twins are reciprocal and not their own twin
   (`TwinNotReciprocal`); a halfedge and its twin share one edge, and the
   edge's halfedge is one of the two (`EdgeMismatch`); a halfedge's `next`
   starts where its twin starts, so consecutive halfedges join end to start
   (`InconsistentWinding`); each vertex's outgoing halfedge starts at that
   vertex (`VertexMismatch`).
5. **`check_euler_poincare`.** See below.
6. **`check_fans`.** Walking from a vertex's outgoing halfedge by
   `twin` then `next` goes round the faces at the vertex. The walk must visit
   every halfedge that starts there; otherwise the faces form more than one
   fan: `NonManifoldVertex`. This catches two pinched vertices or two shells
   touching at one vertex, which the Euler formula would let through
   (decisions.md, PR #26 and its edit: the design is manifold-only, and
   accepting them needs radial-edge).
7. **`check_shells_connected`.** From a shell's first face, crossing each edge
   to the face on the other side reaches every face of the shell and no face
   of another shell; an empty shell fails: `ShellNotConnected`.
8. **`check_finite`.** Every vertex position is finite: `NonFinitePosition`.
9. **`check_coincidence`.** See below.

### The Euler-Poincare check

The formula from design.md, `V - E + F - (L - F) - 2(S - G) = 0`, is checked
**for each shell** with any whole number of handles `G`, and `G` is not
stored (decisions.md, PR #26: storing it was rejected as nothing needs it and
every operator would have to maintain it; a single count for the whole body
was rejected as errors in two shells could cancel).

For one shell, the code counts halfedges `H` (which is `2E`), loops `L`, faces
`F` and the distinct vertices `V` reached through loops and halfedges, with `S`
= 1. Doubling the formula gives `2V + 4F + 4G = H + 2L + 4`, so with
`gained = 2V + 4F` and `lost = H + 2L + 4`, the check is
`gained <= lost` and `(lost - gained) % 4 == 0`: `G = (lost - gained) / 4` must
be a non-negative whole number. This keeps everything in unsigned integers.
A shell that fails is `EulerPoincare`. The formula itself is Mäntylä's
[1] as design.md gives it; the integer rearrangement is mine, checked
against the code.

What it does not catch is why the fan and connectedness checks exist: a stray
torus, or two vertices pinched together, can satisfy the formula.

### Coincidence and transitivity

Vertices closer than the linear tolerance are coincident. Coincidence is not
transitive: A and B can coincide, and B and C, without A and C. The kernel's
rule (design.md, Validity rules that follow; the model is Parasolid's [2]) is
that this makes the body invalid: if A~B and B~C then A~C must hold, else
`CoincidenceNotTransitive` at the middle vertex B.

How `check_coincidence` does it:

1. **Candidate pairs.** Comparing every pair is quadratic, so `candidate_pairs`
   puts the points on a hash grid of cells `2 * linear` wide, keyed by the
   *bits* of the floored quotient of each coordinate, and pairs up points in
   the same or neighbouring cells (27 cells). Two points closer than the
   tolerance are at most one cell apart on each axis. The doc comment gives the
   argument at large offsets: below `2^52 * linear` the division is accurate to a
   quarter cell, and beyond it neighbouring `f64` values are at least one
   tolerance apart, so close points share a coordinate and a cell. Rejected:
   sorting on one axis (quadratic when vertices share a coordinate), a k-d
   tree (more code for the same result), and cells one tolerance wide (rounding
   far from the origin can split them) (decisions.md, PR #43).
2. **The decision.** Each candidate pair is asked through
   `Point3::coincides_with`, which is exact ([chapter 02](02-exact-predicates.md)).
   The grid only narrows which pairs are asked and decides nothing
   (decisions.md, PR #69).
3. **The check.** For each vertex, take its coincident neighbours; every pair
   of them must also be coincident.

Consequences worth knowing: a pair of distinct vertices that are coincident
with each other, and with nothing else, is valid; the check only forbids the
non-transitive chain. The tests (`coincidence_must_be_transitive`,
`coincidence_boundary_is_the_tolerance_itself`,
`random_points_agree_with_checking_every_triple`) include gaps exactly at the
tolerance (apart) and one `f64` either side, at offsets 0, 1 and 1e6.

## Loop winding: lowest corner, holes, sense

`validate()` also checks that each loop winds the right way in its face's
(u, v) space (design.md, Orientation: outer loops anticlockwise about the
outward normal, holes clockwise). `check_winding` goes through each face's
loops, outer first, and compares what `winding` finds with what the sense
requires:

- sense `true`: the outer loop must wind counter-clockwise in (u, v), holes
  clockwise (the outward normal is `S_u x S_v`, anticlockwise in (u, v));
- sense `false`: every loop must wind the other way.

In code, `anticlockwise = (index == 0) == face.same_sense`, with index 0 the
outer loop. A mismatch is `WrongLoopWinding` at the loop.

**Finding the winding of a loop of straight p-curves** (`Body::winding`).

1. Take the (u, v) start of each halfedge's p-curve. The p-curve has the edge's
   parameter, so a halfedge running *against* its edge starts at the end of the
   p-curve's domain, not the start.
2. Find the **lowest corner**: lowest `v`, then lowest `u`.
3. Take the first corner different from it going forward and the first going
   back (zero-length edges give repeated corners, skipped).
4. The winding is the sign of `orient2d(previous, corner, next)`:
   positive is counter-clockwise, negative clockwise.

Why that works: for a simple polygon the lowest corner is on the convex hull,
so the polygon turns there the way it winds as a whole, and one exact
determinant decides it. The alternative, the signed area summed in `f64`, rounds
and loses the sign of a sliver one ulp off a line (a test shows plain `f64`
wrong on such cases) (decisions.md, PR #72). Both neighbours are strictly
later than the corner in the chosen order, so they lie in one open half-plane
from it; the turn is straight only if they lie on the same ray, meaning the
loop doubles back on itself. That gives `DegenerateLoop` (also returned when
every corner is the same point). A NaN or infinite coordinate, which
`evaluate` should already refuse, is `NonFinitePosition`.

The comparison orders corners with `total_cmp` after adding `0.0`, because
`total_cmp` sorts `-0.0` below `0.0`, which could pick a collinear corner at
the same height and report a valid loop as degenerate (decisions.md, PR #75).

**A loop of one `Circle2`** (a closed edge on a circle) is judged by the way
the circle turns: counter-clockwise if the circle's own winding and the
halfedge's direction agree, otherwise clockwise. A halfedge against the edge
reverses it.

The rule assumes a simple polygon. Nothing yet checks that p-curves do not
cross, so for a self-intersecting loop the answer is meaningless
(enhancements.md, Self-intersecting loops; PR #75's stress test).

## What is skipped, and why

Three kinds of loop are skipped without a fault, "because there is nothing
this can decide" (the doc comment of `validate`), so nothing checks their
winding:

- a loop with any p-curve other than `Line2` or `Circle2`, including one with
  no record;
- a loop of several p-curves where any is a `Circle2`, that is, mixed arcs and
  lines, such as a slot or rounded rectangle;
- a loop with no edges, a lone vertex, which has no extent.

Mixed loops are the planned extension: the winding would be taken at the lowest
point including the arcs, or by Green's theorem (decisions.md, PR #72's
Revisit; enhancements.md, Winding of mixed line and arc loops).

A loaded body (`from_record`) is checked with `validate_structure` only, so
winding is not checked on load either (enhancements.md, Checking loaded
records in full).

## Faults reference

| `Fault` | Raised by | Meaning |
|---|---|---|
| `DanglingHandle` | `check_handles` (and any link followed later) | a link refers to a removed or non-existent entity |
| `OwnerMismatch` | `check_owners` | a face and shell, or loop and face, do not refer to each other exactly once |
| `LoopNotClosed` | `check_loops` | `next` from a loop's halfedge does not visit exactly its halfedges, or `prev` does not lead back |
| `TwinNotReciprocal` | `check_edges` | a halfedge is not its twin's twin, or is its own |
| `EdgeMismatch` | `check_edges` | an edge and a pair of twins do not refer to each other |
| `InconsistentWinding` | `check_edges` | a halfedge does not end where the next one starts (both sides of an edge run the same way) |
| `VertexMismatch` | `check_loops`, `check_edges` | a vertex's outgoing halfedge starts elsewhere, or is missing though the vertex is not the lone vertex of exactly one loop |
| `EulerPoincare` | `check_euler_poincare` | a shell's counts satisfy the formula for no number of handles |
| `NonManifoldVertex` | `check_fans` | the faces around a vertex do not form one fan |
| `ShellNotConnected` | `check_shells_connected` | a shell is empty, in several parts, or shares an edge with another shell |
| `NonFinitePosition` | `check_finite`, `winding` | a vertex has a NaN or infinite coordinate, or a p-curve would not evaluate |
| `CoincidenceNotTransitive` | `check_coincidence` | a vertex coincides with two that do not coincide with each other; the entity is the middle vertex |
| `WrongLoopWinding` | `check_winding` (`validate` only) | a loop winds the wrong way for its face's sense |
| `DegenerateLoop` | `winding` (`validate` only) | a loop of straight p-curves encloses no area at its lowest corner |

`Fault` is `#[non_exhaustive]`, so new checks are not a breaking change.

## References

1. M. Mäntylä, *An Introduction to Solid Modeling* (1988): the Euler-Poincare
   formula as written in design.md. Named in design.md; not opened for this
   chapter (source to confirm for details beyond the formula).
2. Parasolid functional description, "Session and Local Precision": named in
   design.md as the source of the transitivity rule and guard band. Not opened
   (source to confirm).
3. docs/design.md; docs/decisions.md, PR #14, #25, #26, #43, #69, #72, #73,
   #75; docs/enhancements.md, Topology. Read in full; each check was read in
   `validate.rs` and the order and fault of each confirmed there.
