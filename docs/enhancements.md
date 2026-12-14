# Possible enhancements

Things that work today but could be better, and limits we know about. None of
these is a task yet, except where an entry says that plan.md has a task that
covers it. An item becomes a task only when the owner adds it to
[plan.md](plan.md), and one that changes the design needs a
[design.md](design.md) change first.

The [decisions log](decisions.md) records why each choice was made, and its
`Revisit:` lines say what would change it. This file collects the
improvements in one place, with the options weighed against each other.

Each entry gives what the limit is, when it would matter, the options with
the recommended one first, what it would cost, and where it came from.

## Topology

### Open boundaries and open meshes

**Limit.** Every edge has two halfedges, and each belongs to a face, so the
kernel cannot store a surface with a real boundary edge. An open surface is
built as a two-sided sheet instead. A mesh with a gap or a hole cannot be
stored at all.

**When it matters.** When importing meshes or STEP open shells, and whenever
a body meant to be a solid has a gap.

**Options**

1. **Free halfedges plus a boundary test.** Recommended.
   - Allow a halfedge with no face, to mark a boundary edge.
   - A shell is closed exactly when it has no free halfedges. This is
     topological and exact, with no geometry and no tolerance.
   - `validate()` names the free edges, so a gap in a body meant to be a
     solid is reported where it is.
   - This would also replace the STEP export rule below.
2. **Body kind flag (solid or sheet)**, set when the body is built, as
   Parasolid and ACIS do. It records intent, not fact: it cannot find a gap
   by itself. It is best combined with option 1, so that "solid with a free
   edge" is a fault.
3. **Paired faces.** A shell is open if every face has a twin with the same
   edges, the same surface and the opposite sense. It handles bent two-sided
   sheets, but not a mesh with a gap.
4. **Signed volume** of zero means a sheet. It needs a volume integral for
   every surface kind, plus a tolerance on "zero".

**Cost.** Option 1 changes the core rule that every halfedge has a face. That
means changes to design.md, the Euler operators, `validate()` and the record
format.

**Plan.** The shared tracks in plan.md take options 1 and 2 together: B1 to B4
add free halfedges, their operators and a body kind, B5 and B6 read and write
open shells with boundary edges, and B7 replaces the STEP export rule below.
B1 is done: a halfedge's type can hold no face. B2 is done: a record can hold
a free halfedge, and `validate_structure()` checks the rules for one. B3's
`remove_face` makes one. B4 is done: a body has a kind, and `validate()`
reports a solid with a free edge, naming the edge of the first one in storage
order. A solid with a gap is no longer silent. The rest is not done.

**Status of STEP export (B2).** Until B6, `export_body` writes an open body
loaded from a record as a closed `MANIFOLD_SOLID_BREP`, without an error,
unless all its faces lie on one plane or cylinder. Options: 1. leave it,
documented on `export_body`, until B6 goes by free edges (recommended; no
breaking change); 2. refuse an open body now with a new `ExportError` variant,
which is breaking, since the enum is exhaustive. Source: B2.

**Source.** PR #81: the STEP export rule calls a shell open when all its faces
lie on one plane or one cylinder. That is correct for every body the kernel
can build today. It would write an open mesh as a closed solid.

### Which shell a boundary cycle is counted in

**Limit.** The Euler-Poincaré check counts each free halfedge in the shell of
its twin's face, and each cycle of free halfedges in the shell of its first
halfedge in storage order. A cycle whose halfedges lie beside faces of two
shells is refused as `Fault::EulerPoincare` on a shell, not with a fault that
names the cycle. The body is invalid either way, so only the message is vague.

**When it matters.** When reading why a hand-built or imported open body was
refused.

**Options**

1. **Leave it.** Recommended: `remove_face` frees the halfedges of one face,
   so every cycle it makes lies beside faces of one shell, and only a
   hand-built or imported body can meet this.
2. **A fault for a cycle that crosses shells**, checked before the count. It
   costs one more pass over the free halfedges.

**Source.** B2 review.

### `cap_boundary` does not check its geometry

**Limit.** `cap_boundary` takes any surface and any p-curves, as long as there
is one for each halfedge of the cycle. Only `validate()` finds p-curves that
do not fit the boundary or a surface that does not hold it.

**When it matters.** When phase 5 builds caps from computed curves, and a
mistake would only show up later.

**Options**

1. **Keep it structural**, like the other operators, and call `validate()`
   after building. Recommended while every caller is a test.
2. **Check the p-curve ends against the vertices** in `cap_boundary`, with a
   new error.

**Source.** B3 part 2.

### A cap with holes, or a face added outward from a boundary

**Limit.** `cap_boundary` closes one boundary cycle with a face that has no
holes. No operator closes several cycles with one face, or adds a face beside
a free edge that leaves part of the boundary open.

**When it matters.** If a task needs to fill a boundary with an island in it,
or to grow a sheet edge by edge, as sewing or mesh import might.

**Options**

1. **A cap that also takes inner cycles**, when a feature needs one.
   Recommended.
2. **MEF-like operators on free corners**, which add one face at a time
   outward from a boundary.

**Source.** B3 part 2. The plan says no task needs faces added outward yet.

### `remove_faces` has no inverse that joins shells again

**Limit.** `remove_faces` can split a shell into several. `cap_boundary` closes
one boundary cycle within one shell, so no operator joins the parts again.

**When it matters.** When an operation that removed faces must be undone, or
when two open shells are to be sewn into one.

**Options**

1. **Undo through history**, keeping the body from before the removal.
   Recommended: it needs no new operator.
2. **A `join_shells` operator**, or a cap that may span cycles of two shells.

**Source.** B3 part 3.

### A boundary cannot touch itself at a vertex

**Limit.** B2 allows at most one free halfedge to start at a vertex, so
`remove_face` and `remove_faces` refuse, with `PinchedBoundary`, a removal
that would leave two: two holes that meet at a corner, or a boundary that
passes one vertex twice. `remove_face` also refuses a face with a hole, a seam,
an edge already free on its other side, or the only face of a shell, where
`remove_faces` with the same face succeeds.

**When it matters.** In phase 5, when a boolean removes faces whose boundary
meets another at a single vertex.

**Options**

1. **Allow a pinched vertex**, with a rule for which incoming and outgoing
   free halfedges link there, in B2's check and in the relinking of
   `remove_faces`. Recommended when a boolean needs it.
2. **Keep the refusal**, and have the caller split the faces first.

**Source.** B3 part 3.

### A sheet's front is not checked across faces

**Limit.** `validate()` has no check of its own that the faces of a sheet
agree on which side is the front. It follows from twins running opposite ways
and from each loop winding about the side its face's sense gives, so a loop
whose winding is skipped (a NURBS p-curve, or lines mixed with arcs) leaves
its face unjudged, as it does for a solid.

**When it matters.** When B5 reads open shells from STEP, whose faces may have
mixed senses.

**Options**

1. Keep it so, and close the gap where the winding check grows (S8)
   (recommended).
2. Compare normals across each edge. That is geometry, needs a tolerance, and
   fails at a crease.

**Source.** B4.

### Which free edge a solid's fault names

**Limit.** `Fault::FreeEdgeOnSolid` names one edge: that of the first free
halfedge in storage order. A solid with several gaps names one of them, and
after a save and load of a body whose slots were reused it can name another
edge than before.

**When it matters.** For a repair tool that wants every gap, or a caller that
compares the edge named before and after a reload.

**Options**

1. Keep it: a `ValidationError` is one fault at one entity, as for every other
   check, and the free halfedges are a walk away for whoever wants all of them
   (recommended).
2. Name the lowest stable ID: one `min_by_key` in `check_kind` in
   `crates/topology/src/validate.rs`. Stable across a reload, cheap.
3. A fault that lists every free edge: a larger error type, breaking.

**Source.** B4.

### An open solid loads, and stays a solid when opened

**Limit.** `from_record` loads the kind without checking it against the free
halfedges, and no operator reads or changes the kind, so `remove_face` on a
solid leaves a solid that fails `validate()` until the caller sets it to a
sheet.

**When it matters.** When import repair lands, or when an operation opens a
body on purpose and should hand back a sheet.

**Options**

1. Keep it: the kind is stated by the caller, never inferred (recommended).
2. Check the kind in `from_record` (`crates/topology/src/record.rs`). Cheap,
   but it refuses half-built and broken solids that repair needs to load.
3. Let an operator that opens a body set the kind it returns. A change to each
   operator's contract.

**Source.** B4.

### `BodyKind` has no wire or compound

**Limit.** A body is a solid or a sheet. design.md has no wire body and no
compound, so `BodyKind` has neither.

**When it matters.** When a task needs a body of edges only, or a body that is
part solid and part sheet.

**Option.** Add a variant. `BodyKind` is non-exhaustive, so that is not
breaking.

**Source.** B4.

### Winding of mixed line and arc loops

**Limit.** `validate()` skips the winding check on loops that mix straight
and circular p-curves. A loop of one edge whose p-curve is an `Ellipse2` is
judged; a loop with an ellipse and any other edge is skipped. It also skips loops with a NURBS
p-curve, even a straight one, loops with a p-curve that has no record, and
lone vertices.

**When it matters.** On faces whose loops mix lines and arcs, such as a slot.

**Option.** Signed area by Green's theorem: exact for line segments, closed
form for arcs. The sign needs care where arcs nearly cancel.

**Source.** PRs #72 and #73.

**Plan.** Task S8 in plan.md, not done yet.

### Self-intersecting loops

**Limit.** The winding rule (`orient2d` at the lowest corner) gives an answer
for a bow-tie loop, but the answer means nothing.

**Option.** A separate check that a loop does not cross itself. That needs
segment intersection, which phase 5 brings. S3 in plan.md leaves the check
out for that reason.

**Source.** Stress test of the phase 2 freeze, against PR #75.

### Checking loaded records in full

**Limit.** `from_record` runs only `validate_structure()`, not the winding
check, so a loaded file with wrong winding loads without error.

**Option.** Run `validate()` once every shape kind in a record can be checked,
or add an option for a strict load.

**Source.** PR #73.

### Coincidence check on a dense cluster of distinct vertices

**Limit.** `validate_structure()` decides coincidence pair by pair, so k
distinct vertices all within the tolerance of each other cost about k^2 exact
comparisons: 16000 take about 2 s in release. Vertices at the same position
cost one, and spread-out vertices a constant each, unless a coordinate over
twice the tolerance overflows an `f64` (about 1e303 mm at the default): those
share one grid cell, and 2000 take about 5 s.

**When it matters.** A crafted or degenerate record with tens of thousands of
distinct vertices packed inside one tolerance, which no modelling operation
produces; `from_record` pays the same cost.

**Option.** Accept a cluster as one clique without comparing its pairs when a
bound proves its diameter under the tolerance, decided exactly (for example
the exact distance between opposite corners of its bounding box). Otherwise,
cap the vertices per grid cell in `from_record` and refuse the record.

**Source.** Stress test of the topology freeze (coincidence speed fix).

### The coincidence grid is as wide as the loosest vertex

**Limit.** `check_coincidence` finds the neighbours of a vertex in a grid of
cells twice as wide as the largest tolerance of any vertex in the body. One
vertex stored at the growth limit, 10 times the session's, makes the cells 10
times as wide on each axis, so a query near a tight vertex visits up to about
1000 times as many candidates as with one tolerance. Each candidate costs one
exact comparison. The answers do not change; only the time.

**When it matters.** A body with one loose vertex among very many tight ones
packed within a few tolerances of each other. Imported bodies, with the import
tolerance on every vertex, have equal values and do not pay for it. A test
with one loose vertex among 2000 tight ones runs in well under a second.

**Options**

1. **One grid for each distinct tolerance value**, queried for each. Recommended
   when it is needed: each grid is as wide as its own tolerance, and the
   queries from a vertex are as wide as the larger of the two.
2. **Leave it.** The growth limit bounds the factor, and a loose vertex is rare.

**Source.** T2 (part 2).

### No test body has a hole right through it

**Limit.** `test-bodies` builds a block with a blind hole, not a through hole.
Every Euler operator keeps a shell's genus, and a through hole has genus 1.

**When it matters.** When a test needs a solid of genus 1 built by operators.

**Option.** Add it once the genus operator exists (P4-20 in plan.md).

**Source.** Task S2.

### No operator splits an edge or merges entities

**Limit.** The rule for a split (copy the edge's value to both pieces) and for
a merge (keep the larger value) is written in the setters' docs and in
usage.md. No operator does either today, so nothing applies the rule and no
test checks it.

**When it matters.** When an operator that splits an edge or merges vertices
or edges is added (phases 4 and 5).

**Options**

1. **Apply the rule in that operator, with tests of both cases.** Recommended.
2. **A shared helper on `Body`** that each such operator calls. More code
   before there is a caller.

**Source.** T1 (part 2).

## Geometry

### The curvature mismatch is a sampled maximum

**Limit.** `curvature_mismatch` looks at sample points only.
- A peak between samples is missed.
- A path that crosses a break and comes back within 1/64 of a stretch is not cut there.
- Breaks closer together than 1e-10 times the larger end of the domain are not told apart.

**When it matters.** When a loft (P4-15) must prove G2 and not only show it.

**Options**

1. **Sample more.** Recommended. The result never falls from `n` to `2n - 1` samples.
2. **A bound from Bezier pieces.** It works for splines only.

**Source.** PR #134.

### A curvature jump where breaks nearly line up

**Limit.** `curvature_mismatch` can report a jump that is only there over a sliver.
- If two surfaces have the same jump at places slightly apart, the sliver between them is a piece of its own and shows the whole jump. A jump from 1 to 9 placed 1e-9 apart gives 8.
- If a path crosses a break in `u` and one in `v` between about 1e-12 and 1e-10 apart, the short piece between them can be read from a neighbouring patch that the path does not enter.

Both make the result too large, not too small.

**When it matters.** For imported or fitted surfaces whose knots agree only to a tolerance.

**Options**

1. **Leave it,** and look at the parameter that is reported. Recommended until a case turns up.
2. **Ignore pieces shorter than the linear tolerance** in model space. It also hides a real narrow span.

**Source.** PR #134.

### Rounding in a small curvature

**Limit.** The error of a curvature is about 2e-16 times the size of the second partials over the first squared, not 2e-16 times the curvature. Measured on nearly flat bicubic patches, the error in 1/mm is:

| Patch size | At the origin | 1 m away | 1 km away |
|---|---|---|---|
| 0.01 mm | 2e-13 | 5e-8 | 5e-5 |
| 1 mm | 2e-15 | 5e-12 | 5e-9 |
| 100 mm | 2e-17 | 5e-16 | 4e-13 |

It is about the same for a true curvature from 0 to 1e-3. It comes from rounding of the stored control points and the partials, so a better formula would not remove it.

**When it matters.** When a mismatch is compared with a limit below these numbers: tiny faces far from the origin.

**Option.** Choose the limit with the size and position in mind, or move the body near the origin.

**Source.** PR #134.

### The box of an arc many turns from zero

**Limit.** The box of a `Circle` arc, shared with the ellipses, places the
extreme points of the curve by `atan2`, and rounding can misplace one that lies
next to the start of the arc. The curve is flat there, but its other
coordinates are not, so the box can come out too big by about `radius * ulp(start)`.
For a radius of 1 km and a start near `MAX_ANGLE` that is about 1e-6 mm. It is
never too small. With a start of 7 radians or less the error is within 1.6
`f64::EPSILON` of the size.

**When it matters.** For a long arc whose parameter starts many turns out.

**Option.** Place the extreme at or after the start by `u.max(start)` before
evaluating it. Not done, since no caller is hurt.

**Source.** The checker's review of G3.

### Derivatives of an `Ellipse2` at the edge of the range

**Limit.** `Ellipse2::derivatives` checks that the point is finite, as the other
shapes do, and not that each derivative is. With vectors near `f64::MAX` it can
return `Ok` with an infinite component. The trait's doc promises `Overflow`
for the position only. A fuzz of extreme bit patterns found it in 3526 of
540845 accepted ellipses. `Circle` and `Ellipse` showed none.

**When it matters.** Only for vectors of the order of 1e308, which no surface
in parameter space has.

**Options**

1. **Leave it.** Recommended until a caller has such a vector.
2. **Return `Overflow` when a derivative is not finite,** which widens the
   trait's promise for every shape.

**Source.** The checker's review of G3.

### Extrusions: thin results and the plane's `v`

**Limit.** `construct` refuses a spline whose control points, seen along the
direction, lie within the linear tolerance of a line, but a profile flat to a
width just above the tolerance is accepted and gives a thin surface. A line
pushed obliquely gives a plane whose `v` is the perpendicular share of the
push, not the distance, so callers use the returned `ParameterMap`. A
cylinder with a direction within the angular tolerance of its axis is a
cylinder, with the sideways error returned as `deviation`.

**When it matters.** A thin surface reaches `validate()`, which sees it. Code
that assumes `v` is the distance for a plane is wrong for oblique pushes.

**Options**

1. **Leave it.** Recommended: the map and `deviation` carry what is needed.
2. **Refuse a thin surface at construction.** Needs the curve's own plane,
   which P4-9 finds, with its tenth-of-tolerance limit.

**Cost.** Small for option 2 once P4-9 has the plane.

**Source.** P4-7 design, 2026-12-13.

### Cone: bounding box, and the normal near the apex

**Limit.** `Cone::bounding_box` works out its own rim extremes, though G3's
shared `arc_bounding_box` now exists. That routine needs one positive
multiple of `x * cos(u) + y * sin(u)` for the whole curve, and a cone rim can
have radius zero (at the apex) or a small negative radius (up to the linear
tolerance past it). The normal is `UndefinedNormal` where the radius is within
the linear tolerance of the apex, and G6's `check_normal` in shape-checks does
not yet accept that error.

**When it matters.** The two copies of the extreme search must be changed
together if the rule ever changes. A face reaching the apex would be reported
by `check_normal` as a failure.

**Options**

1. **Let `arc_bounding_box` take a signed radius,** and call it once per rim.
   Recommended once G6 and G7 need the same for the sphere and torus.
2. **Leave it.** The cone's copy is tested on its own.
3. **For the normal,** G6 makes `check_normal` accept `UndefinedNormal` up to
   the tolerance. Recommended; no trait change.

**Cost.** Small for option 1; G6 owns option 3.

**Source.** PR #167, task G5.

## Numerics

### Scaled limits in the remaining shape checks

**Limit.** The shared shape checks (`shape-checks` crate) scale their
derivative limits to each shape, but the normal check still uses the fixed
`ROUNDING` (1e-12). Below about 1e-6 mm it falls into its "either answer is
accepted" branch. For a small shape far from the origin, rounding of the
position dominates the derivative limit, so the check is only about 1e-6
relative there.

The derivative limit can also be too tight, and report a fault on a right
shape. It allows for rounding by the size of the point, not of the terms that
add up to it. On a thin rotated plane that passes near the origin, with its
frame's origin far along it, large terms cancel to a small point. A face of a
rotated 1000 x 10000 x 5.6e-5 mm block with a corner at the origin is reported
2.1e-5 off where 1.6e-7 is allowed. The same plane passes with its frame's
origin at the origin, or 1000 mm away from it.

**When it matters.** For very small features, small features far from the
origin, or thin rotated faces that pass near it, in shape tests.

**Options**

1. **Scale each limit to what it measures.** Recommended: the normal check's
   to the shape, as the derivative check does, and the derivative check's
   rounding to the largest term of the point, not the point alone.
2. **Choose where shapes are tested.** Test offset shapes centred at the
   origin as well, as the wrong-derivative tests already do, and thin planes
   with their frame's origin at the origin.

**Source.** PR #85. Stress test of 88de55b.

### An exact extent predicate

**Limit.** Bounding-box and extent comparisons stay in plain `f64`. The audit
in PR #69 found none that decides topology.

**Option.** Add one when a comparison of that kind first appears, built the
same way as `coincident`: a filter, then exact arithmetic.

**Source.** PR #69.

### Exactly coplanar `orient3d` is slow

**Limit.** `orient3d` on exactly coplanar points, which is common for points
on a plane face, takes about 90 times as long as a call the filter decides,
because the filter cannot decide and the exact expansion runs.

**When it matters.** When many predicates run on planar data.

**Option.** A cheaper exact path for the zero case, such as a staged
adaptive evaluation that stops early.

**Source.** Stress test of aa7f2c2.

### Ten times a decimal session tolerance can be a step under the decimal value

**Limit.** The growth limit is the `f64` product `10 * linear`, rounded to
nearest, and a stored value is compared with it as plain `f64`. With a session
tolerance of `1e-6` the limit is `9.999999999999999e-6`, so the literal `1e-5`
is refused by one step; with `1e-5` the limit is exactly the literal `1e-4`.

**When it matters.** A caller that sets an entity to "ten times the session
tolerance" as a decimal literal, for a session that is not `1e-5`.

**Options**

1. **Keep it, and say so in the docs.** Recommended: callers can read the limit
   from `max_entity_linear()` and pass that. It is cheap to change later in
   `Tolerance::max_entity_linear`.
2. **A few steps of slack** in the comparison. A value just over the limit then
   passes, and "exactly at the limit" has no clear meaning.
3. **The exact real comparison `x <= 10 * s`.** The bound is not an `f64`, so
   no caller or test can name the value exactly at it.

**Source.** T2 (part 1).

## Fitting

### A rank check that can miss ill-conditioning

**Limit.** The solver's rank check compares the smallest `|R_ii|` with the
largest. That ratio is never below `1 / cond(A)`, but it can be far above
it: some triangular matrices have a ratio near 1 and a condition number
that grows exponentially with their size. So a system can pass the check
and still be solved inaccurately.

**When it matters.** When a fit passes the check but its coefficients are
wrong, most likely with many columns and data that barely meets the
Schoenberg-Whitney condition. B-spline matrices built from well-spread data
have not shown it.

**Options**

1. **An incremental condition estimate** on `R` (Bischof, 1990), at
   `O(columns * bandwidth)`, checked against the same threshold.
   Recommended: it keeps the band and the row-by-row solver.
2. **Column pivoting**, which makes the diagonal ratio a reliable estimate
   but breaks the band and the row-by-row scheme.
3. **Singular values of `R`**: exact, but dense and `O(columns^3)`.

**Source.** Task 30.

**Evidence (stress test of aa7f2c2).** The check also passes some exactly
rank-deficient systems: about 13 in 160k random cases, with ratios from
1.3e-12 to 8.9e-10, all just above the 1e-12 threshold.

### Interpolating very uneven parameters

**Limit.** Interpolation is an error (`NotInterpolated`) when the control points
grow so far past the data that rounding alone misses a point by more than 1e-12 of
the data's size. Two parameters much closer together than their values do this,
and so does a high degree.

**When it matters.** When real data has nearly repeated points. In 18,000 random
walks with centripetal parameters and degree 2, 3 or 5, none was refused.

**Options**

1. **Fit by least squares** with fewer control points. `approximate_curve` (task 32) chooses them, but it fits to a tolerance and does not interpolate.
2. **Refine the solution** once, with the residual in higher precision.

**Source.** Task 31.

### An end with a derivative but no position

**Limit.** A fit can fix an end's position, or its position and derivatives. It
can't fix a derivative and leave the position free.

**When it matters.** When noisy data has a known direction at an end but no known
end point.

**Option.** Write the second control point in terms of the first, and solve for the
first. It stays banded.

**Source.** Task 31.

### Input the solver and parameters refuse

- **Rows in order.** `BandedLeastSquares` takes rows in order of their first
  column, which is how a B-spline fit with sorted parameters produces them.
  Unsorted rows would have to be sorted by the caller.
- **Repeated points.** A point equal to the one before it is an error for
  every parameterization. An option to drop repeats would need to say which
  of the caller's indices survive.
- **No minimum-norm solution.** A rank-deficient system is an error. A fit
  that wants to carry on (for example, by fixing a free control point)
  would need column pivoting or regularisation.
- **Fit tolerance and model tolerance.** `FitTolerance` is not compared with
  the model's `Tolerance`. A fit tolerance tighter than the model's linear
  tolerance cannot be told apart from coincidence and might be refused once
  fits build edges.
- **Parameters near the smallest `f64`.** Ten parameters one subnormal step apart
  (`i * 5e-324`) are refused with `Overflow`, because a basis value over so short
  a span is not finite. The error is right but does not say that the span is the
  cause.

**Source.** Task 30.

### Approximation adds one knot at a time, at data parameters only

**Limit.** Each pass adds one knot and fits again, so a curve that needs `k` knots is fitted `k` times, and the time grows about with the square of the rows when many knots are needed: 0.39 s, 1.6 s and 6.8 s for 1000, 2000 and 4000 noisy rows at degree 1 with no limit on knots. Every knot is a data parameter, so the knots are not placed where an optimiser would put them. A true corner in the data at degree 2 or more is made by many knots, where one knot repeated `degree` times would be exact; to a tolerance far under the spacing of the data it can be out of reach (degree 2, spacing 1/400: 1.4e-4).

**When it matters.** For thousands of rows with a loose budget, or for data with sharp corners at a high degree.

**Options**

1. **Leave it.** Recommended.
2. **Insert a knot in every span over the tolerance at once.** Fewer passes, at the cost of more knots.
3. **Repeat a knot** at a corner that is found, which needs a rule for finding one.

**Source.** PR #130.

### One tolerance for all points

**Limit.** The tolerance is one number for the whole fit. There is none for a single point, or one at each end.

**When it matters.** When some points are known to be more exact than others, such as a data point that a neighbouring edge shares.

**Option.** A weight or tolerance for each point, which the stopping test and the least squares would both have to take.

**Source.** PR #130.

### The bound between points measures the data's polyline

**Limit.** `curve_sag_bound` compares the curve with the straight lines between the data points, not with the shape the data came from. A curve fitted to a coarse sampling of a bulge passes it while the source is far away. The bound is also not tight: about twice the true distance at degree 2, 4/3 at degree 3 and 6/5 at degree 5 on a smooth curve through close data.

**When it matters.** When the data is sampled coarsely compared with the source's curvature. S7 (the p-curve fit) has its own bound on the source's error.

**Options**

1. **Leave it,** and add the source's own distance to its chords where it is known. Recommended.
2. **Make the bound tighter,** by cutting each piece again, at the cost of more work.

**Source.** PR #131.

### An error in one set of a shared fit does not name the set

**Limit.** A fault in the data of one set (a non-finite point, parameters out of order, too many derivatives) is returned without the set's index. Only `DomainMismatch` names one. A set with too few rows for the shared knots stops all the curves with `SchoenbergWhitney`, and the error does not say which set it was.

**When it matters.** For a loft with many sections, where the caller has to find the one at fault.

**Options**

1. **Leave it.** The caller fits each set alone to find it. Recommended.
2. **A wrapper error holding the set's index and the error,** at the cost of a larger error type that is no longer `Copy`.

**Source.** PR #132.

### A fitted surface has free boundaries

**Limit.** `least_squares_surface` fixes no corner, edge or tangent. The surface is near the grid's boundary and not on it, so two surfaces fitted to grids that share a line of points do not share an edge.

**When it matters.** When a fitted surface has to meet another face, or pass through its corners.

**Options**

1. **Leave it.** Lofts take their boundaries from curves. Recommended until a caller needs more.
2. **Fit the four boundary curves first** with fixed ends, then the inside with them held. Each step splits into the two directions, but the result is not the nearest surface of all that have those corners.
3. **The whole system with constraints,** which needs a sparse solver.

**Source.** PR #138.

### Surface approximation makes two fits for each knot

**Limit.** Each step fits the whole surface twice, with one more knot in `u` and one more in `v`, and keeps one. A diagonal ridge to 1e-3 at degree 3, about 17 interior knots each way, takes 0.25 s for 101 by 101 points and 1.7 s for 201 by 201. The choice looks one knot ahead, so the knots are not the fewest possible, and a feature that runs diagonally takes many knots in both directions. The largest residual can rise with a knot, and a stop reports the last fit. Where two choices tie exactly, rounding decides between them.

**When it matters.** For grids of hundreds of points each way that need many knots.

**Options**

1. **Leave it.** Recommended.
2. **Keep one direction's factorisation** while the other is tried, since only one changes.
3. **Add several knots in a step.** Fewer passes, at the cost of more knots.

**Source.** PR #139.

### No bound on a fitted surface between the grid points

**Limit.** `approximate_surface` is within its tolerance at the grid points. Between them nothing is promised. On one smooth surface sampled 21 by 21 the distance to the source stayed under the tolerance, but that is a measurement.

**When it matters.** When the grid is coarse, or the tolerance has to hold everywhere.

**Option.** The control points of each Bezier patch against the bilinear patch of the four grid points around it, as `curve_sag_bound` does with segments.

**Source.** PR #139.

### Parameters from distances can fit badly

**Limit.** Parameters are worked out from the distances between points, and know nothing of the shape. Where the spacing is very uneven the fit can be poor with no warning. Data that is exactly a quadratic surface, with 25 lines spaced geometrically, is missed by 0.065 with centripetal parameters and fitted exactly with its own. A fit on given knots does not report a miss; `approximate_surface` does.

**When it matters.** For data with strongly uneven spacing whose own parameters are not known.

**Options**

1. **Leave it.** A caller who knows the parameters gives them. Recommended.
2. **Correct the parameters** by projecting each point on the fit and fitting again (Hoschek, 1988), at the cost of several fits.

**Source.** PR #140, case S1 of `crates/fit/tests/corpus_hard_inputs.rs`.

### A fitted surface does not keep a pole

**Limit.** Where one side of a grid is one point, the fit leaves the control points of that side a little apart. On three quarters of a cap they differ by 1.8e-3, the surface misses the data by 0.036, and it runs just past the pole, so the normal there is defined and points into the sphere.

**When it matters.** For any grid with a pole or a tip, once a face is built on the surface.

**Options**

1. **Leave it** until phase 4 decides how a collapsed side is represented. Recommended.
2. **Hold the side at the point** when all its points are equal, which is a fixed boundary.

**Source.** PR #140, case S2 of `crates/fit/tests/corpus_hard_inputs.rs`.

## NURBS

### A tighter box for NURBS curves and surfaces

**Limit.** `NurbsCurve::bounding_box` is the box of the control points. It
always holds the curve, since weights are positive, but can be much larger
than the curve: a control point pulled far out by a small weight (an arc
near half a turn) stretches it. `NurbsSurface` has the same limit. `NurbsCurve2`
has no box at all, as `Curve2` asks for none.

**When it matters.** When boxes start to prune intersection or proximity
searches, which phase 3 does not yet do.

**Options**

1. **Split at the knots into Bezier pieces** and take the union of their
   control boxes. Recommended. Task 26 has what it needs for
   curves, and PR #128 for surfaces.
2. **Subdivide** each piece until its box is within a tolerance of the curve.
3. **Solve for the extremes** of each coordinate, the roots of a polynomial
   per span: exact, but needs a polynomial root finder.

**Cost.** Option 1 is a few lines over task 26's splitting.

**Source.** PR #88 (task 25).

### Breaks at removable knots

**Limit.** Every distinct interior knot is listed as a break, even where the
control points make the curve smooth across it (a knot that could be
removed). The shape checks and tangents then treat it as a place where
derivatives may jump, which is safe but splits work needlessly.

**When it matters.** When a fitted or imported curve has many removable knots
and something iterates over its breaks.

**Option.** Knot removal (The NURBS Book, ch. 5) at import or after fitting,
within a tolerance, rather than a smoothness test inside `breaks()`, which
would make the break list depend on a tolerance. P4-3 in plan.md writes knot
removal; nothing calls it after import or fitting yet.

**Source.** PR #88 (task 25).

### Degree elevation loses digits at a high degree

**Limit.** `elevate_degree` splits into Bezier pieces, raises each and takes the
added knots out again with `remove_knot`, so it inherits the removals' rounding.
The change grows with the degree and the number of interior knots, not only
with the degree. Measured in Rust with simple interior knots at random
spacing, size 1: about 1.3e-4 at degree 8 with 10 knots, 1.1e9 at degree 12 with
10 knots; with weights 0.2 to 5, 39 of 40 such curves at degree 12 and every
one at degree 16 to 24 are refused with `ElevationFailed`. The test
`a_curve_whose_added_copies_will_not_all_come_out_is_refused_by_name` keeps one
such curve (degree 12, 10 knots, weights 0.625 to 5), and a seeded search of
40 curves with knots a multiple of 1/16 apart and weights a multiple of 1/8 gave
39 of 40 at degree 12 with 10 knots, and 40 of 40 at degrees 16, 20 and 24 with
10, 6 and 10 knots; degree 13 with 4 knots, 14 with 3, 16 with 2 and 20 or 24
with 1 knot gave none. Two simple knots at
degree 24 with weights 0.2 to 5 lost about 2% of the size in a float
prototype. The returned `DegreeElevation::bound` covered the change in every
measured run, so nothing is silently wrong. Up to degree 5 the change is a few
ulps.

**When it matters.** When P4-10 (compatible sections) raises curves to a common
degree above about 8, or with many interior knots.

**Options**

1. **Elevate as a mean of polar forms by knot insertion.** Recommended if
   P4-10 needs higher degrees. A control point of the degree `p + 1` curve is
   the mean, over the knots in its window, of the control points of the same
   curve on knots with every other interior knot added once more: the polar
   form of the raised curve is the mean of the old one with one argument left
   out (Prautzsch, "Degree elevation of B-spline curves", 1984; Ramshaw,
   "Blossoms are polar forms", 1989; both recalled, not opened). Every step is a
   convex blend of existing points, nothing is extrapolated, and no knot is
   removed. On the same curves it changed the shape by at most 2.4e-15 (11
   ulps of the size) at every degree to 24 and refused none, against the
   losses above. It needs about 130 lines in a new module and the blend of
   `insert.rs` moved into a shared helper, and its 31 tests were checked against
   exact fractions from two unrelated routes. It changes the route the plan
   names, so the plan's P4-4 entry needs the owner's edit. The rejection of
   it for now is in decisions.md under the P4-4 pull request.
2. **Do nothing; the caller reads the bound.** Today's behaviour, and enough
   while no caller raises curves above about degree 8.

**Source.** PR #162 (task P4-4).

### Shape-check false positives near piece ends of rational splines

**Limit.** The shared shape checks report a fault on about 10% of random
smooth rational splines, at samples at the very end of a smooth piece. The
curve's derivative matches exact arithmetic to 1e-12 there; the check's
finite-difference error model underestimates the truncation error near piece
ends for rational curves.

**When it matters.** When the checks are run on arbitrary rational splines
rather than chosen ones.

**Option.** Widen the error model near piece ends, or use a one-sided
stencil there.

**Source.** Stress test of aa7f2c2.

### Finite-difference checks of high-order rational derivatives

**Limit.** The shared shape checks confirm NURBS derivatives against finite
differences to order 6 only. From order 8, on short pieces of a rational
cubic, the finite difference is less accurate than the derivative it checks
(1.8e-7 off where 1.6e-7 is allowed, while the derivative is within 1.5e-15
of exact rational arithmetic). Orders up to 16 are checked against closed
forms instead: the rational arc, and polynomial splines.

**When it matters.** If a curve family has no closed form to test against.

**Option.** A higher-order difference stencil in `shape-checks` for orders
above some threshold, or a check against a derivative computed in
double-double arithmetic.

**Source.** PR #88 (task 25).

### Points at extreme weights, parameters and coordinates

**Limit.** `point_at` can be wrong, without an error, in three corners:
- **Beside a knot, with uneven weights.** The place of `u` in its span is
  rounded, as if `u` moved by under an ulp. With weights in a ratio R that shows
  as an error of about R * 4e-17 of the control points' spread, in the last
  1e-12 or so of a span: 4e-14 for a ratio of 1e3, 4e-5 for 1e12.
- **At a subnormal distance from a knot.** The place can round to 0, so with
  weights such as 1e-100 and 1e300 the curve jumps from one control point to
  the next at `u` = 5e-324.
- **Control points about 2^970 times apart,** with weights near the bottom and
  top of the range: the larger point's small share is dropped.

`NurbsSurface` points have the same three corners.

**When it matters.** Not for modelling: the first is an ulp of the parameter,
and the others need coordinates, weights or parameters far outside the model
range.

**Options**

1. **Leave them.** Recommended.
2. **Form both shares of a span from their own differences** on the fast path
   too, which fixes the first for spans that don't start at 0, but changes the
   bits of ordinary results.
3. **Keep the place in the span, and the blend, as wide numbers** on the slow
   path, which fixes the other two there.

**Source.** Stress test of 28f4e6a.

### Derivatives where one weight dominates

**Limit.** A derivative is worked out to within rounding of the terms that are
summed for it, not of itself. Where one weight far outweighs the rest, the curve
is almost still and the terms nearly cancel, so a tiny derivative can have few
right digits. If the terms are over about 2^1075, `NurbsCurve`, `NurbsCurve2` and
`NurbsSurface` return `Overflow`, though the exact derivative may be finite. `NurbsSurface`
takes its partials relative to the control point with the largest share, which
removes most of this. Points around 1e-300 apart are a corner of their own: with
uneven weights the ordinary numbers underflow, and a first derivative or partial
can come out as exactly 0.

**When it matters.** For relative accuracy of derivatives that are negligible
beside the curve's size over its span. Weights a modelling operation makes lose
only a few digits.

**Options**

1. **Leave it.** Recommended.
2. **Take the points relative to the point at `u`,** not the first control
   point, which removes most of the cancellation but changes the bits of
   ordinary results.

**Source.** PR #99.

### A normal at a collapsed side or a pole

**Limit.** `NurbsSurface::normal` is `UndefinedNormal` wherever `S_u` or `S_v` is exactly zero, and where the sine of the angle between them is 16 EPSILON or less. A sphere's pole has a normal as a limit, but at a general collapsed side the limit differs with the direction of approach.

**When it matters.** A loft whose end is a point, or a revolved profile that reaches the axis.

**Options**

1. **Leave it,** and let the caller step in from the pole. Recommended.
2. **Take the limit from higher partials** where it is the same from every direction, and refuse the rest.

**Source.** PR #121.

### Normals where a partial has lost its digits

**Limit.** The guard of 16 EPSILON assumes that each first partial is right to a
few units in the last place. Where the terms of one cancel, it has lost more
digits, and `normal` can return a direction that is noise. That happens with one
weight far above the rest, and on a net whose points all lie on one line, where
the exact partials are parallel and the rounded ones are not quite.

**When it matters.** For surfaces that are degenerate, and for weights that an ordinary modelling operation does not make. `checked_normal` with a tolerance is the way to find such a place.

**Options**

1. **Leave it.** Recommended.
2. **Scale the guard by the size of the terms** summed for each partial.

**Source.** PR #121.

### The shape checks reject a right surface whose partial is zero along a line

**Limit.** The finite-difference check in `surface_fault` compares a partial with a difference of lower ones. Where a partial is exactly zero along a whole line, such as `S_uv` along the equator of a sphere patch, the difference holds only rounding, and the check calls a right answer wrong. `NurbsSurface`'s tests use a patch that starts above the equator for this reason.

**When it matters.** For a test of any surface with such a line.

**Options**

1. **Leave it,** and pick test surfaces without one. Recommended.
2. **Scale the rounding bound by the size of the terms** the difference is made from.

**Source.** PR #121.

### Strict order of the angle map at neighbouring values

**Limit.** `AngleMap` increases, but only to rounding. Between two adjacent `f64` values the computed map sometimes steps back: 0.2% of 2.3 million pairs tried. The error against the exact map stays under 1.3 EPSILON of the angle's size (at least 1).

**When it matters.** Only to a caller that relies on strict order between adjacent values, for example a root finder bracketing at the last digit.

**Options**

1. **Leave it.** Recommended.
2. **Clamp each result to its neighbour's,** which costs a second evaluation per call.

**Source.** PR #123.

### A tilted arc refused for its corner

**Limit.** The distance from the plane is tested at the control points. A corner of an arc is up to `sqrt(2)` times as far out as the arc itself, so a tilted arc whose points are all within the tolerance can be refused.

**When it matters.** For an imported circle tilted off its plane by nearly the tolerance. Not for modelling.

**Options**

1. **Leave it,** and let the caller pass a looser `Tolerance`. Recommended.
2. **Measure the curve itself,** a closed form per shape, to accept the exact band.

**Source.** PR #124.

### Surfaces cannot be restricted

**Limit.** A surface takes knots, gives its curves at a constant parameter and
can be split in two at a `u` or `v` (PR #159), but cannot be restricted to a
range or made from unclamped knots. A curve can do both.

**When it matters.** When an operation wants a smaller surface for a trimmed face, or a file has a surface with unclamped knots.

**Option.** The curve operations of task 26, in each direction. Restriction can be two splits; the weights must be scaled over the whole net, as for insertion.

**Source.** PR #128; splitting added by PR #159.

### A surface crease between samples

**Limit.** `find_surface_creases` samples each break line
`CREASE_SAMPLES_PER_SPAN` (8) times per span of the other parameter and
keeps the largest angle. A crease that is sharp only between two samples, a
fold that dies out along its line, is not seen.

**When it matters.** For surfaces whose folds are narrow along the line, such
as a fillet that blends into a crease over a small part of a long span.

**Options**

1. **Leave it,** and raise `CREASE_SAMPLES_PER_SPAN` if a real case is
   missed. Recommended: one constant, and the results stay the same function
   of the surface.
2. **Refine adaptively** between samples whose angles differ, down to a
   stated tolerance. Finds narrow folds, but the answer then depends on the
   stopping rule.
3. **A caller-set sample count.** Changes the signature.

**Cost.** Option 1 is one line; option 2 a day, with its tests.

**Source.** PR #158.

### A crease on part of a line cuts the whole line

**Limit.** `NurbsSurface::split_at_creases` cuts along the whole of each
crease line, even where the crease covers only part of it, so every piece
stays a rectangle in `(u, v)`. Smooth parts of the line are cut too.

**When it matters.** When faces want the fewest pieces, or a fold that dies
out leaves a cut through smooth surface that later operations must sew.

**Options**

1. **Leave it** until faces can be trimmed. Recommended: a rectangle is all a
   `NurbsSurface` can be.
2. **Report the covered range** of each crease, so that a face can cut only
   there with a trimming curve. Changes `SurfaceCrease` and the return of
   `split_at_creases`.

**Cost.** Option 2 is a day, once faces can be trimmed.

**Source.** PR #159.

### A cusp inside one polynomial piece

**Limit.** `find_creases` tests only the breaks a curve lists. A cusp inside
one polynomial piece, where the tangent turns round with no knot there, is
not found.

**When it matters.** For fitted or imported data that has a sharp corner and
no knot at it.

**Options**

1. **Leave it:** put a knot at the cusp, which makes it a break, as usage.md
   says. Recommended.
2. **Sample inside spans** for a vanishing first derivative. Has no natural
   stopping rule.

**Cost.** Option 2 is half a day.

**Source.** PR #154.

### The join of a closed curve

**Limit.** `find_creases` does not examine where a closed curve's end meets
its start, since that is not one of its `breaks()`.

**When it matters.** For a closed profile with a corner at its start.

**Options**

1. **Leave it,** and compare the end tangents with `angle_between`, as
   `with_start` does when it moves the start. Recommended.
2. **A closed-curve option** on `find_creases`. Changes the signature.

**Cost.** Option 2 is an hour.

**Source.** PR #154.

### Rounding read as a crease

**Limit.** The crease rule has no allowance for rounding in stored control
points. At the default angle a smooth join can read as creased: a 0.1 mm
circle 100 m from the origin has join angles near 1e-10.

**When it matters.** For small features far from the origin.

**Options**

1. **Leave it:** the caller passes a larger crease angle. Recommended, as the
   rule stays exact.
2. **An allowance** scaled by the size of the coordinates. The rule then
   depends on where the part is.

**Cost.** Option 2 is a few hours.

**Source.** PR #154.

## STEP

### Checking against a real reader

**Limit.** The exported files have been checked only by our own tests. Some
details have never been checked against a real STEP reader:
- the AP242 protocol year;
- `MANIFOLD_SURFACE_SHAPE_REPRESENTATION` for open bodies;
- two coincident faces with opposite sense in one `OPEN_SHELL`.

**Option.** Read the golden files in one or more independent STEP readers,
and record which ones accept them. This could run in CI if a reader under an
allowed licence can run there.

**Source.** PRs #66 and #81.

### Voids, shared surfaces, per-entity tolerance

- **Voids.** A body with more than one shell is refused. With voids it would
  become `BREP_WITH_VOIDS`.
- **Shared surfaces.** One surface entity is written per face. Sharing them
  would make files with many faces on one surface smaller.
- **Per-entity tolerance.** Done by T3: export refuses a caller's
  uncertainty under the largest tolerance stored on the body. The file still
  has one uncertainty; see "The file's uncertainty is one number".

**Source.** PR #81.

### A refitted p-curve aims at a tenth of the tolerance

**Limit.** Import works out each p-curve in closed form, on lines and circles
only, and stores on each edge the arc its p-curve was moved round a cylinder
(T3). When spline import lands, a p-curve is fitted, and its error adds to the
edge's stored value.

**When it matters.** Spline import (phase 5, the STEP track). A fit that uses
the whole import tolerance leaves an edge with no margin: the surface at its
p-curve is then at the tolerance from the curve, and a strict check fails.

**Options**

1. **Fit to a tenth of the import tolerance** and add the measured error to the
   edge's stored value, as the arc is added today. Recommended.
2. **Fit to the whole tolerance**, which leaves no margin and is refused by a
   strict check at the edge of it.

**Source.** T3, part 1 (plan.md).

### An imported edge's value has no room for rounding

**Limit.** An imported edge stores the next `f64` above a bound on its
curve's distance from its faces' surfaces (plus a p-curve's move round a
cylinder), worked out in `f64`. S3's check of the surface at each p-curve
against the curve measures the same distance in `f64` another way, strictly.
The two differ by a few units in the last place of the coordinates. On a plane
square to an axis they agree, but on a plane square to no axis, or where a
cylinder's p-curve was moved, the sampled distance comes out up to about
`1e-14` mm over the stored value (`1e-15` on a unit cylinder at the origin,
more far from it). So, with both tasks in, such an imported body passes S3's
check at `ImportedBody::tolerance` but can fail it at the kernel's `1e-5` by
that much, on an edge that stores a value. `tests/import_tolerance_fit.rs`
shows it: its check allows `64` units in the last place of the largest
coordinate, and fails without that allowance.

**When it matters.** When S3 and T3 are both on the development branch, and a
caller checks an imported body with gaps at the kernel's tolerance, not at the
tolerance it was imported at, as the docs ask.

**Options**

1. **Allow for rounding in S3's check of the surface at a p-curve**, a few
   units in the last place of the largest coordinate, as tolerant modelling
   does elsewhere. Every producer of a tight value gains from it, fitted
   p-curves too. Recommended.
2. **Store the bound plus a rounding allowance on each imported edge**, in
   `crates/step/src/import/gaps.rs`. Local to import, but every exact boundary
   moves by the allowance: a gap just under `1e-4` mm would store more than
   `1e-4`, and fail the growth limit at the kernel's tolerance.
3. **Leave it**, since the docs ask that an imported body be worked on at its
   import tolerance.

**Source.** T3, part 1 (plan.md), found with S3's `validate_geometry` from its
branch.

### The file's uncertainty is one number

**Limit.** A STEP file states one length uncertainty, and a body may store a
tolerance on each vertex and edge. Export must state at least the largest, so
one loose edge sets the looseness of the whole file for a reader, and import
with `use_file_uncertainty` applies the file's value to the whole body (it
still stores what it measures on each entity).

**When it matters.** A body with one edge at `1e-4` mm and the rest at the
kernel's tolerance, read by a system that takes the file's uncertainty as the
tolerance of every entity.

**Options**

1. **Keep one number**, which is all the context entity holds. Recommended.
2. **Write a tolerance per entity** as well, if readers in the corpus are
   found to use one.

**Source.** T3, part 3 (plan.md).

### The import tolerance rises one step a round trip at the file's value

**Limit.** A file whose uncertainty is `u` and that has a gap of exactly `u`
imports, with `use_file_uncertainty`, at `next_up(u)`, and the entity stores
`next_up(u)`. Exported, the file must state `next_up(u)`, and read back it
imports at `next_up(next_up(u))`. The stored value does not move; the
tolerance does, by one `f64` step, once.

**When it matters.** Hardly: one step of `f64` is far below any real
tolerance. A file passed back and forth keeps the same stored values.

**Options**

1. **Leave it.** Recommended.
2. **Use `u` itself when no entity is at `u`**, which needs the gaps measured
   before the tolerance is chosen.

**Source.** T3, part 3 (plan.md).

### What import accepts beyond the exporter's output

**Limit.** Import reads what `export_body` writes, and a few equivalent
forms: an `EDGE_CURVE` or a bound marked `.F.`, a face whose one bound is a
plain `FACE_BOUND`, integers where reals are meant. Files from other systems
may also have:
- a length unit other than the millimetre (refused by name, not converted);
- several bounds with none marked outer;
- p-curves (`SURFACE_CURVE`, `PCURVE`), which are refused, not read;
- shared `ORIENTED_EDGE` instances, or two bodies in one file.

The file's own uncertainty is read only when the caller asks
(`ImportOptions::use_file_uncertainty`, T3); by default the caller's tolerance
is used.

**When it matters.** When the corpus of real files the plan mentions is
built.

**Option.** Add each form with a file that needs it and a test for it, as
the corpus grows. Converting units is a scale on every length read, in
`import/model.rs`; X2 in plan.md is that task, and is not done yet.

**Source.** PR #89 (task 37).

### Faults found while linking an imported body

**Limit.** `Body::from_record` runs `validate_structure()` and drops the body
when it fails, so its `ValidationError` holds handles to nothing. The import
then names the shell's instance for that fault, not the vertex or loop it
was found at. Faults found by `validate()` afterwards (winding) name their
own entity.

**When it matters.** When a malformed file is non-manifold at a vertex, or
has vertices whose coincidence is not transitive.

**Option.** Have `LoadError::Invalid` carry the stable ID of the entity, as
well as or instead of the handle. This is a change to `topology`'s public
error type.

**Source.** PR #89 (task 37).

### Values the writer accepts and the reader refuses

**Limit.** `Part21Writer` accepts a value nested deeper than the reader's
default limit of 64 levels, and writes it; `step::read` then refuses the
file with `NestingTooDeep`. The writer's documentation says what it accepts
is validated as it goes in. Nothing the exporter writes nests that deep, so
only hand-built values are affected.

**When it matters.** When a caller builds deeply nested values by hand and
expects any file the writer produces to read back.

**Options**

1. **Have the writer refuse values deeper than the reader's default limit.**
   Recommended: one depth check where values are validated, and the writer
   and reader then agree.
2. **Document the mismatch** on the writer and leave it.

**Cost.** Small: a recursive depth count in the writer and a test at the
limit and one past it.

**Source.** Stress test of aa7f2c2.

### Reals that underflow read as zero

**Limit.** A real too small for `f64`, such as `1.E-400`, is read as `0.0`,
while one too large is `RealOutOfRange` (PR #82 chose this). A non-zero value
in the file silently becomes zero.

**When it matters.** Only for hand-written or corrupted files; the writer
never produces such a value.

**Options**

1. **Refuse a non-zero literal that reads as zero**, as overflow is refused.
   Recommended if any file in the wild is found to rely on it.
2. **Keep it** and document it at the reader.

**Cost.** Small: check the mantissa's digits for a non-zero one when the
parsed value is zero, and a test each way.

**Source.** Stress test of aa7f2c2.

### A body the exporter writes that import refuses

**Limit.** A face on a cylinder bounded only by a lone vertex validates and
exports, but import refuses it ("a face on a cylinder must have edges"),
because without edges its extent round the cylinder is unknown. The same
body on a plane round-trips. design.md expects import to accept what the
exporter writes.

**When it matters.** For bodies built with a lone-vertex face on a cylinder,
which no current operation makes on purpose.

**Options**

1. **Import such a face as covering the full turn**, with the `v` range from
   the vertex widened by the tolerance. Recommended if such bodies are made.
2. **Refuse it at export** so the asymmetry is caught earlier.
3. **Document it** as a known limit.

**Cost.** Small for any option; option 1 needs a decision on the `v` range.

**Source.** Stress test of aa7f2c2.

### Short edges the exporter writes and import refuses

**Limit.** The kernel accepts an edge longer than its own tolerance, 1e-5 mm,
and `export_body` writes it. `import_body` at its default tolerance refuses a
line shorter than 1e-4 mm ("extent ... is zero within tolerance"); one of
exactly 1e-4 mm is read. So a valid block 5e-5 mm thick does not read back.
With the kernel's tolerance in `ImportOptions` it does.

**When it matters.** For bodies with edges between 1e-5 and 1e-4 mm, such as
slivers left by an operation.

**Options**

1. **Document it** on `export_body` and `ImportOptions`: read a file this
   kernel wrote at the kernel's tolerance. Recommended, since it works today.
2. **Let the caller ask import to use the file's own uncertainty** when it is
   smaller than the import tolerance. T3 does this only for one at or above it,
   so a smaller one is ignored; using it would be a change to the comparison
   in `import_body` (`crates/step/src/import/mod.rs`), and a smaller tolerance
   would refuse files that import today.
3. **Refuse such a body at export.** This would stop files that other systems
   may read.

**Cost.** Small for any option. Test an edge at, just under and just over
1e-4 mm.

**Source.** Stress test of 88de55b.

### An arc with the wrong sense is accepted

**Limit.** An `EDGE_CURVE` on a circle whose `same_sense` is wrong names the
other arc between the same two vertices. For a line, import sees that the
vertices run against it. For an arc both choices fit, so import can accept the
wrong one. On a half-cylinder, changing the top arc's `.T.` to `.F.` puts that
arc on the wrong side, and `validate()` passes. The bottom arc's is refused,
for the winding of the side face.

**When it matters.** For files from other systems that get this flag wrong on
part of a circle.

**Options**

1. **Wait for the planned checks** (S3 and S8 in plan.md), and have import run
   them. Recommended. Either would catch the half-cylinder:
   - S3b, on the side face: the p-curves do not meet. The loop ends a full
     turn in `u` from where it starts.
   - S8a, on the top face: its loop of a line and an arc runs the wrong way
     round.

   S3a would not: the p-curve is made from the wrong arc, so the two agree.
2. **Check in import alone** that each loop on a cylinder closes in `u`. This
   is less work, but repeats part of S3b and does not cover planes.

**Cost.** Option 1 adds a call in import and a test with this file, once
either task is done.

**Source.** Stress test of 88de55b.

### Plane origins far from the face

**Limit.** A plane whose placement origin is very far along the plane (about
1e15 mm) from its face imports and validates, but its p-curves, computed
relative to that origin, lose precision: they evaluate through the surface
about 0.06 mm from the edges' curves. Origins up to 1e6 mm were fine.

**When it matters.** Only for files with absurd placements; no real model is
that large.

**Options**

1. **Refuse a placement origin beyond a sanity limit** (for example the
   model-size bound design.md assumes), naming the instance. Recommended if
   this is ever met.
2. **Re-centre the plane's origin** near the face before computing p-curves;
   this changes the surface's stored frame, so a round trip would not keep
   it.

**Cost.** Small for option 1.

**Source.** Stress test of aa7f2c2.

### Cylinder faces near the import tolerance

**Limit.** Import checks each gap alone, and places p-curves by rounding, so on
a cylinder:
- gaps that are each under the tolerance can add up: a circle centre and a seam
  vertex both off left p-curves up to 1.6 tolerances from their edge curves;
- seam vertices off to opposite sides, more than a tolerance apart in all, are
  refused as "longer than a full turn", which is a misleading message. Whether
  such a face is refused can depend on the edge its loop starts at; one that
  is accepted is sound;
- a hole within about 2e-5 mm of the seam line is moved a whole turn, and the
  face is refused;
- a band bounded by two circles with no seam edge is refused;
- from a radius of about 3e10 mm, far outside the model range, the 2^-47 rad
  grid makes valid circles fail, and a few pass with p-curves over tolerance.

**When it matters.** Files from systems that write periodic faces without a
seam edge, and parts with several loose gaps on one face.

**Options**

1. **Add the missing seam** to a band with two rims on import. Recommended
   first, since such files are valid STEP.
2. **Check each p-curve against its edge curve** after import, with the
   geometric validity check (S3 in plan.md, not done yet), which bounds the
   total gap.
3. **Refuse a radius past the model range** by name.

PR #100 tests that a hole is moved by a whole turn when it should be. The hole
close to the seam line is still open.

**Source.** Stress test of c8c4d0b.

### The default reference direction is the kernel's own

**Limit.** A placement that leaves out its reference direction gets one that
the kernel picks. That is right for planes, cylinders and circles, whose shape
does not depend on it. It would be wrong for an ellipse, or anything else that
is not round about its axis.

**When it matters.** When import gains ellipses or other such shapes.

**Options**

1. **Refuse an ellipse that leaves it out,** by name. Recommended until the
   format's own default can be taken from a source whose terms allow it.
2. **Use the format's default** once there is such a source.

**Source.** PR #94.

### Splines in STEP

**Limit.** Export refuses a body with a `NurbsCurve` edge or a `NurbsSurface`
face, and import refuses spline entities. A body with only spline p-curves
exports, since p-curves are not written.

**When it matters.** As soon as a body has a fitted or lofted edge.

**Plan.** Tasks S4 to S6 in plan.md, not done yet.

**Source.** PR #126 and PR #129.

### Reversing a reversed curve can fail

**Limit.** `reversed()` mirrors each interior knot `k` to `fl(fl(a + b) - k)`.
The sum is rounded in the binade of the larger end, so a knot within an ulp of
the other end can come back on that end, and the second reversal of a curve
that reversed once is refused with `KnotsCollide`. The stress run found it in
about 3 of 10,000 random curves, all with a knot within an ulp or two of an end
and ends in different binades.

**When it matters.** When an operation reverses a curve and later reverses it
back, as a loft or a sweep that flips a section may, on curves with knots
packed against an end.

**Options.** (1, recommended) Mirror from the nearer end: `b - (k - a)` for a
knot in the lower half, `a + (b - k)` in the upper, where the difference with
the near end is exact for close knots, so the round trip is exact there; it
changes the formula recorded for P4-2 and can move other knots by an ulp. (2)
Keep the rule and let a caller that reverses twice keep the original curve
instead of reversing back.

**Source.** PR 161, from the pre-freeze stress run.

### Reversing a curve with many knots drifts its parameters

**Limit.** `reversed()` gives each interior knot `k` the value `fl(fl(a + b) - k)`,
and each such step rounds. Measured against the exact reversed knots, the
parameters of a curve with about 500 knots were off by up to about 1206 ulps
(degree 1, weights 0.2 to 5; the median was about 145), and a curve with 256
knots by about 240. With 64 knots or fewer the error stayed small. The
curve is the same curve to rounding at every parameter; what drifts is where
its knots sit.

**When it matters.** In a long chain of reverses and joins, as a loft or a
sweep over many sections may make, where the drift of each step can add to the
next and knots packed closely can collide (see the entry above).

**Options**

1. **Compute the reversed knots relative to the domain ends, in compensated
   arithmetic.** Recommended. `b - (k - a)` for a knot in the lower half and
   `a + (b - k)` in the upper, with the sum of the pair kept exact by a
   two-sum, so the error no longer grows with the number of knots. It changes
   the formula recorded for P4-2 and can move knots by an ulp.
2. **Accept and document it.** The error is far under the linear tolerance for
   any length of curve in use.

**Source.** This session's measurement of reversed curves of 1 to 500 knots at
degrees 1 to 25 (task P4-2).

### Long chains of knot operations lose digits at a high degree

**Limit.** In a chain of 64 operations that repeats insert, split, join,
reverse and the removal of a knot's `p` copies, the curve drifted by up to
about 3e9 ulps of its size at degree 25, 7.6e4 at degree 16 and 1.8e3 at
degree 12. At degree 8 or less it stayed under about 1.2e3 ulps. The
measurement did not separate the steps, so how much comes from the removals
and how much from the reversals (see "Reversing a curve with many knots drifts
its parameters") is not known. The bound `remove_knot` returned stayed honest: it was above
the true change in every measured run.

**When it matters.** For P4-10, compatible sections, which raises curves to a
common degree: `elevate_degree` takes each added knot out again, so it meets
this at high degree (see "Degree elevation loses digits at a high degree").
The bound still tells a caller the result is poor, but a wide bound is of no
use to a loft.

**Options**

1. **Cap the degree P4-10 elevates to**, and record the cap in decisions.md.
   Recommended while no task needs a higher degree.
2. **Use a better-conditioned removal formulation**, for example one that
   solves for the removed control points from the nearer side of the knot, so
   that the large cancelling terms do not appear.

**Source.** A measurement of chains of knot operations at degrees 1 to 25,
made during the freeze before the release of PRs #158 to #168 (tasks P4-3 and
P4-4).

## Operations

### The change report names faces, edges and vertices only

**Limit.** A report has no entries for loops, halfedges and shells, so a
caller cannot ask what became of a loop.

**When it matters.** When a feature needs to follow a loop, for example the
inner profile of a sketch through an edit.

**Options**

1. **Work it out from the faces and edges** when asked. Recommended, since a
   loop is a face and its edges in order.
2. **Entries for loops**, which every operation would then have to write.

**Cost.** Option 1 is a function beside the report. Option 2 changes
design.md and every operation.

**Source.** PR 164.

### A change report is checked by IDs, not by geometry

**Limit.** `Report::check` proves that every entity is accounted for. It does
not check that a piece lies on the entity it names, or that a kept entity is
unchanged.

**When it matters.** When an operation has a bug that writes a wrong but
complete report.

**Options**

1. **A geometric check in each operation's own tests.** Recommended.
2. **A checker that takes the bodies** and compares shapes. It needs a
   tolerance, where the check is now exact, and the operands, which the
   operation has consumed.

**Cost.** Option 1 is part of testing each operation. Option 2 is a task of
its own.

**Source.** PR 164.
