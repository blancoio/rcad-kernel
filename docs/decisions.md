# Decisions

New entries are one file each in `docs/decisions/PR-<number>.md`; the entries below stay here.

## Before the initial commit (1) — 2026-09-13

Chose to nest crates under `crates/` rather than the repo root, and to
declare `version`/`edition`/`publish` once in `[workspace.package]` with
each crate inheriting via `.workspace = true`. Rejected declaring these
per-crate, which duplicates across the ~7 crates the workspace will
eventually hold.

`cargo-deny`'s `[licenses] private = { ignore = true }` does not exempt a
crate just for being a local workspace member — it keys off `publish =
false` in the crate's manifest. Set `publish = false` on `[workspace.package]`
explicitly rather than assuming workspace membership implies "private" to
the tool. Confirmed by installing `cargo-deny` locally and re-running
`cargo deny check licenses` before and after: the `private.ignore` setting
alone left all three crates failing as unlicensed.

Edit (2026-12-12): This entry is not about PR #11, which added 2D curves and
has its own entry below. It came with the repository's initial commit, before
PRs were numbered here.

Edit (2026-12-14): Retitled from "PR #11" to mark it as a decision from before the initial commit; the text above is unchanged.

## Before the initial commit (2) — 2026-09-14

`Tolerance::is_parallel` treats antiparallel directions (angle within
angular tolerance of π, not just of 0) as parallel. Rejected: only
angle-near-zero counting as parallel. For most CAD purposes a line and its
reversed direction are the same line, so a reversed edge/tangent shouldn't
read as "not parallel" to call sites built on `is_parallel`. Parasolid's
angular precision is the source of the `1e-11` tolerance value; the
antiparallel decision itself is ours, not something their docs state.

`Tolerance::new` returns a `ToleranceError` local to the `numeric` crate,
not a shared kernel-wide error type. Rejected: defining a shared error type
now. This is the first fallible API in the codebase, so there's no second
data point yet for what a shared "typed kernel error" needs to represent —
guessing its shape from one caller risks designing it around the wrong
case. Revisit once `geometry` or `topology` need their own fallible
constructors and a real common shape is visible.

Edit (2026-12-12): Like the first PR #11 entry, this came with the initial commit
and is not about this repository's PR #18.

Edit (2026-12-14): Retitled from "PR #18" to mark it as a decision from before the initial commit; the text above is unchanged.

## PR #3 — 2026-12-11

Parameter domains are always finite, so `Line` and `Plane` are bounded.
Rejected: infinite domains, which put infinities into bounding boxes.

Domain checks are exact and callers clamp. Rejected: applying the linear
tolerance, which is a length and has no fixed meaning in parameter space.

`derivatives` returns every order up to the one requested, capped at 16 in
the shared containers. Rejected: no cap, where a bad order from an FFI caller
panics or exhausts memory; and a cap per shape, which a new shape can forget.

`Surface::normal` follows `S_u × S_v`. Rejected: always outward from solid
material, which depends on the face using the surface.

`Line` and `Plane` parameters are distances in mm, with directions
normalized. Rejected: letting the direction's length scale the parameter.

`Line` and `Plane` reject a length or side below linear tolerance at
construction. Rejected: accepting them and leaving `validate()` to find them.

`GeometryError` is local to `geometry`. Rejected: a shared kernel error
type, revisited as the `Tolerance` entry asked; two crates' errors still have
no variant in common.

## PR #4 — 2026-12-11

Seams are explicit, as in OpenCascade: a full `Cylinder` has an ordinary
closed `u` domain, parameters never wrap, and a face going all the way round
has a seam edge used once from each side. Rejected: avoiding seams, as ACIS
does, which gives the lateral face two boundary loops with neither of them
the outer one, and makes every parameter-space operation handle wrapping.
Both halfedges of a seam lie on one face, so p-curves must be per halfedge.

There is no `Arc` type. An arc is a `Circle` whose domain is shorter than a
full turn, as a `Line` is a bounded segment, so code that needs to know
whether a circle is closed must look at its domain, not its type. Rejected: a
separate `Arc`, which would duplicate every method to differ only in its
domain. Cheap to reverse: an `Arc` wrapping a `Circle` can be added without
changing existing callers.

`Circle`'s parameter, and `Cylinder`'s `u`, is an angle in radians. Rejected:
arc length in mm, as `Line` uses, which makes a full turn depend on the
radius. Expensive to reverse once p-curves are written in these parameters.

A radius, arc length or height below linear tolerance is rejected at
construction, and exactly at it is accepted, as for `Line` and `Plane`.
Rejected: a minimum angle for arcs, since whether an arc's ends are distinct
points depends on its length.

Angular domains may start anywhere but cover at most one turn, checked as
`end > start + TAU`. Rejected: `length() > TAU`, where rounding rejects some
full turns, and a tolerance on the angle.

## PR #6 — 2026-12-11

P-curves get their own 2D curve type, as task 6a after the halfedge types.
Rejected: building it before task 6, which would hold up topology; task 6 only
has to decide where p-curves are stored. Rejected: reusing the 3D `Curve` with
`z = 0`, which lets a parameter-space curve pass for a model-space one.

## PR #8 — 2026-12-11

`Edge` is a distinct arena type and holds the 3D curve. Rejected: folding it
into `HalfEdge.twin`, where the curve is either stored twice or on an
arbitrarily chosen twin, and an edge has no handle of its own for a stable ID
or a per-edge tolerance to attach to. A distinct `Edge` can also own more than
two halfedges if radial-edge is ever needed.

P-curves live on `HalfEdge` directly, as Parasolid attaches SP-curves to fins.
Rejected: a side table. Keyed by (edge, face) it is ambiguous on a seam; keyed
by (halfedge, face) the face is redundant, since a halfedge has only one, and
every operator must keep the table in step with the arena. The field itself
arrives with the 2D curve type in task 6a. Rejected: an optional or
placeholder field now, which would let a missing p-curve look valid.

An edge's `halfedge` is the one running along its curve. Rejected: a separate
direction flag, which could disagree with it.

A loop is bounded by either a lone vertex or a cycle of halfedges, as an enum.
Rejected: an optional halfedge, which loses the only link from a face to a
vertex that has no edges yet, the state MVFS creates.

Curves and surfaces are held as `Arc<dyn … + Send + Sync>`. Rejected: `Box`,
which cannot be shared by the two faces a split leaves on one surface, and
`Rc`, which would tie a body to one thread.

The arena is our own. Rejected: the `slotmap` crate, for a small amount of
code with no `unsafe`.

A slot whose 32-bit generation runs out is retired. Rejected: wrapping, which
makes old handles valid again, and failing the removal, which would block an
edit over a storage detail. Running out of 32-bit indices is an error from
`insert`.

Handles do not record their arena, so one used on another body is not
detected. Rejected: an arena ID in each handle, which makes every link larger
and needs a global counter to assign, against the design's rule on global
state.

Other crates get only shared references to a body's arenas, and entity fields
are crate-private. Rejected: public setters, which would allow wiring handles
outside Euler operators.

## PR #11 — 2026-12-11

A p-curve shares its edge curve's parameter: equal domains, and the same point
within tolerance at every `t`. Both halfedges' p-curves therefore run the way
the edge's curve does. Rejected: independent parameters, as OpenCascade allows
with a flag on the edge, where matching a point on an edge to its faces needs
a search. The cost is that p-curves of free-form intersections must be fitted
to the 3D parameter. Expensive to reverse once operators rely on it.

`Line2` keeps its velocity as given. Rejected: normalizing it, as `Line` does,
which breaks the shared parameter and mixes units where `u` is an angle.

`Circle2` has an explicit winding. Rejected: always counter-clockwise, which
cannot share a parameter with a circle on a plane facing against its axis.

Parameter-space shapes take no tolerance. Rejected: the linear tolerance,
which is a length in model space.

## PR #12 — 2026-12-11

Every body of a model shares one `IdSource`, a required argument of
`Body::new`. Rejected: a counter per body, where combining two bodies forces
renumbering, which the design forbids; a global counter, which the design also
forbids; and random IDs, which need a source of randomness and make test
output differ between runs. Expensive to reverse once IDs are persisted.

One untyped `StableId` serves every kind of entity. Rejected: an ID type per
kind, as handles have. The feature tree and STEP export hold IDs of mixed
kinds, and since no two entities share an ID, a lookup in the wrong kind fails
instead of reaching another entity.

IDs are stored beside entities, in `Entities`. Rejected: a field in each
entity, which replacing the entity could change.

Edit (2026-12-11): "expensive to reverse" applies to the rejected counter per
body. Moving from it to a shared source would be expensive once IDs are
persisted; narrowing the shared source later would be cheap. Models created
separately can still have equal IDs, so importing one into another needs its
own answer.

## PR #14 — 2026-12-11

Euler operators attach edges at a `Corner`: a loop's lone vertex, or the start
of a given halfedge. Rejected: naming only the vertex, which is ambiguous once
it has two edges. Expensive to reverse, since every caller names corners.

`make_edge_vertex` only adds a vertex with no other edges. Rejected:
Mäntylä's general form, which splits a vertex and shares out its edges. That
moves the ends of edges whose curves are already fixed.

Operators do not check geometry. Rejected: checking that curves and p-curves
meet their vertices, which needs a tolerance in every operator and repeats what
`validate()` has to do anyway.

An operator that fails partway removes what it added. Rejected: leaving the
body for `validate()` to reject, which loses the caller's model.

Edit (2026-12-12): `validate()` does not check geometry either: it checks
links, counts, connectivity, finite positions and coincidence, not that curves
and p-curves meet their vertices. Nothing checks that yet. The reason to keep
it out of the operators still holds; where it should live instead is open.

## PR #21 — 2026-12-12

`make_edge_face` returns the halfedge on the new face, so the order of its
corners decides which side is new. Rejected: always the old face's side, where
undoing the split would need the twin. Expensive to reverse, since every caller
depends on it.

A split can put the new face on another surface, given a p-curve for each
halfedge that moves. Rejected: always sharing the surface, which needs a
separate operator to change it before solids with faces on different surfaces
can be built.

Holes stay with the old face when it is split. Rejected: sorting them between
the two, which needs geometry that operators do not look at.

## PR #22 — 2026-12-12

`kill_edge_make_hole` makes a hole of the part its halfedge runs to. Rejected:
working out which part is inside, which needs geometry.

A hole moves to another face by joining it to a loop, splitting the face and
cutting it free. Rejected: a separate operator to move one, which would repeat
what these three already do.

No operator changes the genus, so a hole through a solid cannot be built yet.
Rejected: adding Mäntylä's KFMRH here, which is outside the task and not needed
by the box or the cylinder.

## PR #25 — 2026-12-12

`validate()` returns the first fault. Rejected: a list of all of them, where one
broken link shows up as many faults.

A fault names its entity by kind and handle. Rejected: a stable ID, which does
not say what kind of entity it belongs to.

Winding is checked between the two sides of each edge. Rejected for now:
checking it against the outside of the solid, which a face does not record.

## PR #26 — 2026-12-12

The Euler-Poincaré formula is checked for each shell, with any whole number of
handles. Rejected: storing the number, which nothing needs yet and every
operator would have to maintain; and one count for the body, where errors in
two shells can cancel.

Fans and connectedness are checked too. Rejected: relying on the formula, which
two pinched vertices or a stray torus satisfy.

Edit (2026-12-12): validate() rejects two shells that share one vertex as a
non-manifold vertex, since the design is manifold-only; rejected accepting
them, which needs radial-edge. It accepts a face with a lone-vertex inner loop
(a point-sized hole), an ordinary intermediate state of the Euler operators.

## PR #28 — 2026-12-12

Operators refuse a non-finite position before inserting anything, using
geometry's `Point3::is_finite`, now public. Rejected: rolling back after the
insert, and a copy of the rule in topology that could drift.

Each refusal gets its own variant (`NotOuterLoop`, `ShellHasOtherFaces`,
`ClosedEdge`), and `ShellHasOtherLoops` is renamed rather than kept. Rejected:
reusing `NotAnotherHole` or `EdgeInsideLoop`, which mean other things.

## PR #29 — 2026-12-12

The coincidence boundary is tested on the gap as stored, found by stepping the
coordinate one float at a time. Rejected: adding the tolerance to the offset,
which rounds past the boundary at 1 and 1e6.

## PR #33 — 2026-12-13

Geometry is saved as a closed enum of records, one per trait, each built back
through its shape's constructor. Rejected: downcasting through `Any`, which
fails silently for unregistered types, and the `typetag` crate, which relies on
linker tricks.

A record holds constructor inputs, so normalized 3D shapes come back equal
within tolerance. Rejected: storing the fields bit for bit, which would need a
second, looser path past the constructors' checks.

`serde` is an optional feature of `geometry`. Rejected: a required dependency,
which every user of the kernel would build.

Edit (2026-12-12): The date is in UTC. Entries from #34 on use the local date,
2026-12-12, so they look older than this one though they came after it.

Edit (2026-12-12): "From #34 on" above should read "the other entries":
#28 and #29 use the local date too.

## PR #34 — 2026-12-12

A body is saved with each entity's links as stable IDs, and loaded in two
passes: entities first, with unlinked handles, then links, then `validate()`.
Rejected: saving arena handles, which are not stable across a rebuild, and
loading by replaying Euler operators, which would need an operator history
that the body does not keep.

The record saves the source's last ID, and loading advances the given source
past it. Rejected: advancing only past the largest saved ID, which would give
out again an ID removed before saving.

Task 11 is split into 11a and 11b in plan.md, at the owner's request, to keep
each review small.

## PR #35 — 2026-12-12

The box builder lives in the test, not the library: the task asks for proof
that the operators compose, not for a box primitive. Rejected: a public
`make_box`, which would be API with no caller yet.

P-curves are worked out from the geometry (the face with the box on a
halfedge's left), not read back from the operators. Rejected: taking each
halfedge's face from the body, which would let a misplaced halfedge pass.

## PR #36 — 2026-12-12

The cylinder's rims are closed edges, one vertex each, made by closed MEFs;
the side is the first face. Rejected: splitting each rim into two arcs at a
second vertex, which avoids closed edges but doubles the rim edges, and the
operators already handle closed edges.

## PR #37 — 2026-12-12

Phase 1's `orient2d`/`orient3d` return the plain sign of the `f64`
determinant, with the signature phase 2 keeps. Rejected: a tolerance band
around zero, as design.md's "tolerance-based" suggests, because an exact sign
has no tolerance, so phase 2 would change every call site, and a band on a
determinant is in area or volume units, not mm.

They take coordinate arrays, since `numeric` sits below `geometry` and has no
point type; overflow and non-finite input give `None`. Rejected: a new error
type, for a case with nothing to report but "no answer".

Task 14 is split into 14a and 14b in plan.md, with the owner's approval,
because phase 1 had no orientation predicate for the corpus to exercise.

## PR #38 — 2026-12-12

Each corpus case keeps its exact answer next to the phase 1 answer, and the
tests assert the phase 1 one. Rejected: asserting only the exact answer with
the failing cases `#[ignore]`d, which hides them from CI; and asserting only
today's answer, which loses what phase 2 must reach.

Exact answers come from how the points are built (a line and plane through
exactly representable points) and, for distances, from integer arithmetic in
the test. Rejected: a big-number dependency, for checks that fit in `i128`.

The near-coincident cases are recorded as a distance-against-tolerance
question, which exact orientation predicates do not settle; whether phase 2
makes that comparison exact is left open.

## PR #39 — 2026-12-12

The corpus's exact coincidence check scales each pair of points by its own
power of two and squares only gaps shorter than the tolerance. Rejected: one
fixed scale for every input, which covered only 1e-6 to 1e-4 mm, and a
big-number dependency, for a check that fits in `i128`.

## PR #40 — 2026-12-12

Orientation predicates rescale their differences by a power of two before the
determinant, so the squares cannot overflow or flush to zero. Rejected:
returning `None` at extreme scales, which is what the code did before.
Rejected: computing the determinant in extended precision, which is the job
of phase 2's exact predicates. A power of two is exact, so every answer phase 1
gave before is unchanged.

## PR #41 — 2026-12-12

Results too large for an f64 fail with a new `GeometryError::Overflow`, checked
where each result is made. Rejected: reusing `NonFinitePoint` or
`InvalidParameterRange`, which name the input as the problem, and returning
`Ok` with infinite coordinates. `Vector3::length` rescales only outside the
range where plain `sqrt(dot)` is exact, so ordinary lengths keep their bits.
Rejected: always rescaling, which would change ordinary results by an ulp and
cost a division.

## PR #42 — 2026-12-12

The usage guide lives in docs/usage.md and runs as doctests of `topology`,
through `include_str!` on a `#[cfg(doctest)]` item. Rejected: a guide with
untested snippets, which drifts from the API. Rejected: the same code in
crate-level rustdoc, which the docs folder and README cannot link to as a page.

## PR #43 — 2026-12-12

`validate()` finds coincidence candidates on a hash grid of cells twice the
tolerance wide, keyed by the bits of the floored quotient. Rejected: sorting on
one axis, which is quadratic when vertices share that coordinate, and a
k-d tree, which is more code for the same result at this size. Rejected: cells
one tolerance wide, which rounding far from the origin can split.

## PR #44 — 2026-12-12

Angular domains must lie within ±2^13 rad, where an angle is stored to under
1e-12 rad, so the full-turn check and the points it places stay well inside
tolerance for a 1 km model. Rejected: an angular tolerance on the full-turn
check, already rejected in PR #4. An exact length check is not ruled out, but
a bound is needed for accuracy either way.

Edit (2026-12-12): Prior art, from public docs and source browsing, not code.
OpenCascade treats a circle as periodic with period 2π, wraps trimmed ranges
back into one period with a caller's tolerance, and bounds magnitude only at
its 1e100 "infinite" threshold. truck and fornjot do not check angular ranges
at all. CGAL's circular kernel avoids angles by storing exact arc endpoints. None
checks the length exactly. An exact check would differ from ours only by under
1e-12 rad inside the bound, and TAU is itself 2.4e-16 off 2π, so we keep the
bound and no exact check.

## PR #45 — 2026-12-12

Example bodies are built by code under `examples/shared/` that the examples
and tests both include by `#[path]`, and the golden tests compare JSON byte for
byte. Rejected: copying the builders into the tests, which drift, and comparing
within tolerance, which the axis-aligned fixtures do not need. Broken inputs are
made by editing a fixture inside the test. Rejected: checked-in invalid
fixtures, which `make_bodies` could overwrite.

## PR #46 — 2026-12-12

Random Euler operator sequences are tested with a seeded generator written in
the tests, not `proptest`. Rejected: `proptest`, a dependency for one test
pattern, in a kernel meant to stay near-dependency-free. Fixed seeds make each
failure repeat; what is lost is shrinking a failure to its smallest case.
docs/design.md now says this, and that a loop may be a lone vertex (PR #8).

## PR #47 — 2026-12-12

A shape's bounding box that overflows reports `Overflow`, as its `evaluate`
does. `NonFiniteBoundingBox` is left for corners passed in non-finite.
Rejected: keeping `NonFiniteBoundingBox` for shapes, which blamed the input
for an overflow the shape caused, and was not what line and plane boxes did.

## PR #51 — 2026-12-12

Phase 2 makes orientation and vertex coincidence exact from coordinates, and
leaves extent, parallel and full-turn checks as tolerant `f64` comparisons.
Rejected: exactness behind `Tolerance` alone, as the old task 16 had it, since
its helpers receive values already rounded. Each exact predicate lands with the
corpus update it causes. Rejected: separate predicate and corpus tasks, which
cannot both pass CI.

## PR #52 — 2026-12-12

Phase 3 is decomposed early into 13 larger tasks, under the owner's waiver of
the 20-30 minute review limit during the alpha push. Rejected: the brief's 23
smaller candidate tasks. Degree elevation moves to phase 4. Rejected: phase 3,
since fitting takes its degree from the caller and only lofts need matching
degrees. Work runs in parallel bundles, each followed by a breaker pass before
its dependants start. Rejected: strictly serial tasks with review as the only
check.

## PR #54 — 2026-12-12

Phase 2's exact decisions are new functions in `numeric` that take
coordinates: orientation, and vertex coincidence. `Tolerance`'s helpers stay
`f64` for tolerant modeling. Rejected: `Tolerance` as the only seam for
exactness, because its helpers receive values already rounded. Extent,
parallel-axes and full-turn checks stay tolerant on purpose.

## PR #55 — 2026-12-12

STEP is AP242 Edition 4, read and written by our own Part 21 code in a `step` crate. Rejected: a STEP crate, which would bring a whole generated schema and break near-dependency-freedom; and AP203/AP214, which AP242 supersedes.
P-curves stay mandatory, as PR #8 made them. The importer computes them: in closed form on planes and cylinders, and fitted on splines, which waits for phase 5. Rejected: making p-curves optional so that files without them load, which would undo the reason PR #8 made them structural. Export leaves p-curves out, since AP242 allows that and most readers compute their own.
Imported entities keep the import tolerance as their own per-entity tolerance. Rejected: tightening them to kernel precision, which rejects gaps their source kernel accepted. Unsupported entities fail by name. Rejected: skipping them silently.

Edit (2026-12-12): Revisit: if a reader rejects our files or our importer meets a schema we can't parse by hand; switching to a generated schema crate would replace only the `step` crate's lower layer, not its API. If imported tolerances prove too loose to boolean, tighten per entity on import, which needs per-entity tolerance (phase 5 draft, task 78).

## PR #58 — 2026-12-12

The README's Rust example runs as a doctest, and docs/readme-guide.md makes that a rule. Rejected: an untested snippet, which drifts silently from the API. Test counts and task tallies stay in STATUS.md, not the README, so the front page has nothing to go stale.

## PR #59 — 2026-12-12

Task 16: exact orientation is our own code. First an `f64` filter with Shewchuk's error bounds, then an exact integer determinant. Rejected: the `robust` crate, a new dependency that is exact only without overflow or underflow; and Shewchuk's expansion arithmetic as the exact stage, which has the same limit. The integer stage is exact for every finite input. An expansion middle stage is to be measured before it is adopted or rejected. The filter applies only when nonzero differences lie within 2^±300, since underflowing products can otherwise fool its bound.

Edit (2026-12-12): Revisit: if the integer stage shows up in profiles or a predicate bug is found; everything sits behind `numeric::orient2d`/`orient3d`, so swapping in another implementation (the `robust` crate included) is a change to one module, checked by the existing corpus and `examples/orient_bench.rs`.

## PR #62 — 2026-12-12

After measuring, Shewchuk's expansion arithmetic sits between the filter and the integers, used when every coordinate is within 2^±300. On exactly degenerate input (points on box faces) it was 4–6× faster than going straight to integers; elsewhere no slower. Rejected: integers alone after the filter, too slow on the degeneracies CAD input is full of. Integers stay as the fallback outside the range and as the check on the expansion stage.

Edit (2026-12-12): Revisit: if benchmarks on real models show the expansion stage rarely runs; removing it falls back to integers with no API change.

## PR #63 — 2026-12-12

Task 23, the owner's decision: the record enums move to a new `records` crate above `geometry` and `nurbs`, and `nurbs` is a crate of its own, so the compiler enforces both boundaries. `records` recognises shapes by downcasting through `as_any()`. Rejected:
- NURBS as a module of `geometry`: cheaper now, but its boundary holds only by convention, and a later split moves more;
- a `record()` method on each trait: it would need `geometry` to depend on the crate above it;
- a visitor trait: more code for the same effect;
- PR #33's open registry: shapes found by name at run time.
The JSON format is unchanged: record tags are shape names, not paths.

Edit (2026-12-12): Revisit: if third-party shapes must serialize without a `records` change, add an open variant or a registry inside `records`; the JSON tags stay shape names, so saved files keep loading.

## PR #64 — 2026-12-12

Task 21:
- One-sided derivatives use `Side::{Before, After}` and default trait methods. Rejected: a signed step or direction, which cannot say "exactly at the break".
- A break is wherever any derivative up to the order cap may jump, wider than plan.md's "not twice differentiable". Otherwise a cubic spline's C''' jump would go unlisted.
- The undefined-normal rule is a magnitude test, |S_u × S_v|·L ≤ tol·max|S_u|·max|S_v| with `<=`. It is a free function over a caller-supplied `NormalScale`, because a surface does not know its face's size. Rejected: an angle test between S_u and S_v, which stays at 90° all the way into a sphere's pole.
- A tangent where C' vanishes comes from the first non-vanishing higher derivative, as a one-sided limit. Rejected: reporting it as missing.

Edit (2026-12-12): Revisit: if the undefined-normal threshold misfires on real faces, the rule is one free function, `normal_is_undefined`, and `NormalScale` is where a different measure of face size would go.

## PR #66 — 2026-12-12
Chose the AP242 Edition 4 schema name with its long-form identifier `{ 1 0 10303 442 7 1 4 }` in `FILE_SCHEMA`. Rejected the bare name without an identifier: the owner picked name plus Edition 4, and readers that ignore the identifier still accept it.
Chose the largest of the body's tolerances as the file's length uncertainty. Rejected the smallest and a fixed default: a reader that merges within the stated uncertainty must not see two of our vertices as apart when we treated them as one.
Chose a writer that refuses a reference to an id it hasn't written. Rejected allowing forward references: Part 21 permits them, but our writers always know their targets first, so a forward reference is a bug.

Edit (2026-12-12): Revisit: if a reader rejects the Edition 4 identifier, drop it from `AP242_FILE_SCHEMA` (one constant). If readers merge vertices we keep apart, change `context_uncertainty` to a different choice; it is one function.

## PR #67 — 2026-12-12
- Coincidence is |a − b| < tol decided exactly: an `f64` filter with a 16ε margin, used only within 2^±300, then bigint. Rejected: keeping the `f64` distance and documenting the error band, which lets `validate()` reject valid bodies.
- `Point3::coincides_with` is the single decision point; `Line::between` builds the line directly instead of through `Line::new`. Rejected: going through `new`, which re-checks the rounded length and can refuse points that are exactly apart.

Edit (2026-12-12): Revisit: if coincidence is ever wanted tolerant again, or faster, `Point3::coincides_with` is the single place it is decided; the filter margin is one constant in `numeric`.

## PR #68 — 2026-12-12
- Phases 4 and 5 are planned early, as drafts in docs/drafts/ and not as plan.md tasks, at the owner's request. Rejected: adding the tasks to plan.md now, which plan.md's own rule (decompose a phase only once the one before is done) and its protected status both rule out without approval.

## PR #69 — 2026-12-12

Task 19, the audit of `f64` comparisons in `geometry` and `topology`. Task 15's line: orientation and vertex coincidence are exact; extent, parallel-axes, vanishing-derivative and undefined-normal checks are tolerant. Nothing needed to move. `orient2d` and `orient3d` have no caller in either crate yet (task 20 is the first), and the only coincidence decision, `Point3::coincides_with`, is already exact.

**Exact predicate (3 sites that decide).**

| Where | Decides | Why |
|---|---|---|
| geometry/src/vector.rs:45 | two points coincide | Delegates to `numeric::coincident`. The one decision point. |
| geometry/src/line.rs:62 | `Line::between` rejects coincident ends | Calls `coincides_with`; agrees with `validate()` (PR #67). |
| topology/src/validate.rs:357, 360, 367 | vertex coincidence and its transitivity | Calls `coincides_with`. The grid in `candidate_pairs` (:433, :456) only narrows which pairs get asked and decides nothing. |

**Tolerant modeling (4 rules, 8 sites).** Each compares a value that is already rounded, or a length with no coordinates behind it, so no exact predicate applies. Rejected for all: exactness behind `Tolerance`, as in PR #54.

| Where | Decides | Why tolerant |
|---|---|---|
| geometry/src/parameter_range.rs:93 (`check_extent`), called from plane.rs:26-27, cylinder.rs:42, circle.rs:39-40 | a range or radius is zero within linear tolerance | A parameter range or arc length is not a pair of model points; the arc length `radius * length` is rounded before it is seen. PR #51 keeps extent tolerant. |
| geometry/src/frame.rs:34 | axes parallel within angular tolerance | An angle from `atan2`, which is not exact; PR #54 keeps it tolerant. |
| geometry/src/side.rs:73 | a derivative vanishes, so the tangent comes from a higher one | Magnitude against linear tolerance of a transcendental result (PR #64). |
| geometry/src/normal_rule.rs:95 | normal undefined | Magnitude test against a relative tolerance (PR #64), with `<=`. |

**Exact `f64` by construction (9 sites).** They compare two stored values or a constructed one against its source, with no rounding step and no tolerance in the question.
- parameter_range.rs:33 (`start < end`), :62 and :67 (full-turn; PR #44 bounds the angles so `start + TAU` is accurate), :80 (`contains` for parameter in domain, exact on purpose per its doc).
- side.rs:19 (`u == domain.end()`, picks the side at the end).
- circle.rs:124 (`u <= end`, selects bounding-box extrema; a misplaced one at an end is already covered by the end points).
- circle2.rs:71 (reads the winding back from the `quarter` that `new` built).
- parameter_space.rs:73 (`!= ZERO`) and vector.rs:91 (`largest == 0.0`): zero vector has no direction.

**Guards, not decisions (grouped by reason).**
- Not NaN or infinite, so later arithmetic means something: `is_finite` at bounding_box.rs:14, circle.rs:34, circle2.rs:42, frame.rs:26, line.rs:51 and :56, line2.rs:23, parameter_range.rs:33, parameter_space.rs:29-34 and :73, vector.rs:32 and :50, normal_rule.rs:24 and :92; the `.finite()` overflow checks in cylinder.rs:103-104 and circle.rs; topology euler.rs:65 and :152, validate.rs:346.
- No direction from a zero or non-finite vector (NaN length after scaling): vector.rs:110, parameter_space.rs:65 and :73, circle2.rs:45, line2.rs:26. No tolerance, by `normalized`'s contract.
- Sign and range of an input: circle.rs:34 (`radius < 0.0`), normal_rule.rs:24 and :92 (`> 0.0`), derivatives.rs:11 and :136 (order caps, integers).
- Bookkeeping, no geometric meaning: min and max for box corners (bounding_box.rs:49, :53), running maxima and grid indices (normal_rule.rs:49, :58, :61, :71), scale by the largest component (vector.rs:90 and :104, parameter_space.rs:60).

**Not `f64`.** Handle, index and count comparisons in topology (euler.rs, handle.rs, arena.rs, validate.rs, including the Euler-Poincare integer check at validate.rs:286) decide structure, not geometry.

Totals: 3 exact predicate, 4 tolerant rules (8 sites), 9 exact by construction, about 30 guards and bookkeeping sites. Fixes made: none, so no new tests.

Edit (2026-12-12): Revisit: if extent checks should be exact too, add a 1-D "difference below tolerance" predicate in `numeric` and call it from `check_extent`; #51 and #54 kept them tolerant on purpose.

## PR #70 — 2026-12-12
- Before a phase PR into `main`, the development branch freezes and the frozen commit is stress-tested; other work waits on side branches. Rejected: branch protection on the development branch, which the owner judged unnecessary for a rule agents follow, and leaving dev open, where the `main` PR's contents would shift under review.
- AGENTS.md only points to CLAUDE.md. Rejected: duplicating the rules, which would drift.
Revisit: if a freeze is broken by accident, add branch protection on the development branch (a repo setting the owner controls).

## PR #71 — 2026-12-12
- design.md now records the per-face `same_sense` flag, the owner's choice for task 20, and maps STEP's `same_sense` to it one to one. Rejected: requiring every surface normal to point out of the solid, which would need inward-facing variants of every shape for holes, and reversed surface copies on STEP import.
Revisit: if no face ever needs `same_sense = false` in practice; dropping the flag means restoring the always-outward rule here and in validate().

## PR #72 — 2026-12-12

Task 20, part 1.
- A face carries `same_sense: bool`: true if the surface normal S_u × S_v points out of the solid. The owner's choice. Rejected: surface normals always pointing out, which would need an inward-normal variant of every surface a hole's face sits on (a cylinder's hole wall), and would make STEP import build reversed copies of surfaces. The flag is STEP's `same_sense` one for one, and reversing a face is a flag flip. A face made by MEF takes the sense of the face it split.
  Revisit: if every face ends up `true` in practice and the flag is only overhead; drop the field from `Face` and `FaceRecord` (old JSON still loads, since the field has a serde default) and require outward surfaces.
- The winding of a line-only loop is decided at its lowest corner (lowest v, then lowest u) by `orient2d(previous, corner, next)`, using the first different corner on each side. That corner is on the convex hull of a simple polygon, so the turn there is the winding, and it is one exact determinant. Rejected: the signed area summed in `f64`, which rounds and loses the sign of a sliver one ulp off a line (a test shows plain `f64` wrong on such cases). A loop of one `Circle2` is judged by the circle's own winding. Mixed line and arc loops, p-curves with no record, and lone vertices are skipped and documented; a zero-area loop is `DegenerateLoop`.
  Revisit: when mixed line and arc loops matter (a rounded rectangle on a face); `winding` in src/validate.rs would take the lowest point of the loop on the arcs too, and the arcs' tangent there decides when the corner is a smooth join.
- The task is split. Part 1 adds the flag and `Body::validate_winding`, with no change to `validate()`. Part 2 fixes test bodies and folds the check into `validate()`. Rejected: one PR that also changes about 45 existing tests and fixtures, which is unreviewable; and a permanent separate call, which contradicts design.md, where `validate()` checks winding. Making the check part of `validate()` showed that many existing bodies were wound wrongly (two-sided sheets with both faces sense true) and that half-built bodies mix p-curves of different faces.
  Revisit: when part 2 lands, `validate_winding` goes away or stays as a thin wrapper.
- `Body::set_face_sense(face, bool)` is how tests make a reversed face. Rejected: a sense parameter on `make_vertex_face_shell`, which changes every caller for something almost all faces leave at true.
  Revisit: if STEP import needs to make faces with a given sense up front; add the parameter then, or a builder.

Edit (2026-12-12): reversing one face is not only a flag flip. Its loops then wind the wrong way, and it would no longer pair with its neighbours, so only a whole body can be inverted (PR #104).

## PR #73 — 2026-12-12

Task 20, part 2.
- `validate()` checks winding, as design.md says. `validate_winding` is removed, since it would be a second name for `validate()`. Rejected: keeping it as a thin wrapper, which gives every caller two ways to say one thing.
  Revisit: if finished-body checks need to differ from the default; add a named method then.
- A body part-built with the Euler operators is checked with a new `validate_structure()`, which is the old `validate()`; `from_record` uses it as well. Rejected: making `validate()` skip what it cannot judge (zero-area loops, p-curves on a different surface from the face's), which would let a finished body with a spur or bad p-curves pass without a word, and would need a tolerant surface-versus-vertex gate in an exact check. Rejected too: giving the box test's spurs correct p-curves, because a vertical edge has no p-curve on the horizontal face it sits in.
  Revisit: when a task checks p-curves against their curves; `validate()` could then judge a loop only when its p-curves are known to be on the face's surface, and `validate_structure` could be dropped from tests that no longer need it.
- A zero-area loop of lines fails `validate()` with `DegenerateLoop`. Loops of mixed lines and arcs, p-curves with no record and lone vertices are skipped and documented. Rejected: skipping zero-area loops too.
  Revisit: mixed line and arc loops, as in part 1.

## PR #75 — 2026-12-12
- Phase 2 stress-test fixes. The winding check chose a loop's lowest corner with `total_cmp`, which sorts -0.0 below 0.0, so a collinear corner with v = -0.0 could be taken and a valid loop reported as `DegenerateLoop`. The comparison now adds 0.0 first, which turns -0.0 into 0.0. Rejected: `partial_cmp`, which needs a fallback for NaN that `total_cmp` already gives.
- The filter-margin tests use cases found by searching against exact rationals with the filter's own expression. Rejected: the earlier search's rearranged determinant, whose rounding differs from the code's and caught nothing.
Revisit: if another -0.0 or NaN ordering appears, normalise coordinates once where p-curves are evaluated instead of at each comparison.

## PR #74 — 2026-12-12
- CI tests on Linux, macOS, Windows and 32-bit Linux, and builds the libraries for wasm32, aarch64 Linux and iOS/iPadOS (aarch64-apple-ios). Rejected: waiting until an FFI crate exists, since platform bugs (64-bit `usize` assumptions, software `mul_add` without FMA, CRLF checkouts) are cheaper to catch while the code is small.
- `.gitattributes` forces LF on checkout. Rejected: normalizing line endings inside the golden-file tests, which would hide a real CRLF in output.
Revisit: if a platform's runner time becomes a burden, drop it to a nightly schedule; if an FFI crate needs a target that hosted runners can't build, add `cross` there.

Edit (2026-12-13): PR #195 changed how these platforms are run: tests use cargo-nextest at opt-level 1, split by crate group on macOS, i686 and Windows, and a prose-docs-only PR skips the test and build jobs. The platform list here is unchanged; the runner-time concern in the Revisit line was met by splitting, not by a nightly schedule. See PR #195 and PR #196.

## PR #76 — 2026-12-12
- The freeze stress test runs as parallel shards, one agent per area or input range, each using every core in release. Rejected: one agent per predicate, which made the coincidence run the slowest part of the phase 2 freeze.
Revisit: if shards start overlapping or missing ranges, give each a written list of the ranges it owns.

## PR #79 — 2026-12-12
- A PR that completes a phase or track updates the README's markers in the same PR. Rejected: leaving it to the PR into `main`, which is how phase 2 reached main still marked 🚧.
Revisit: if markers keep drifting, check them in CI against STATUS.md's milestones.

## PR #81 — 2026-12-12

Task 35.
- Stable IDs travel in entity names, as `rcad:<n>`, on every entity made from a kernel entity: `VERTEX_POINT`, `EDGE_CURVE`, `ORIENTED_EDGE`, `EDGE_LOOP`/`VERTEX_LOOP`, `ADVANCED_FACE`, the shell. Geometry, bounds and the product entities stay unnamed. Rejected: empty names, which make STEP useless as persistence for anything that refers to entities by ID, since a re-import would give every entity a new one. IDs are unique across entity kinds, so the number alone is enough; the prefix keeps them apart from names a foreign tool wrote.
  Revisit: if foreign readers show the names as clutter, or import meets files whose IDs collide with a model's own, make the names an export option and have import fall back to fresh IDs.
- Output order: faces by stable ID; each loop from its halfedge with the lowest ID; vertices, edges and curves where a face first uses them (the writer allows backward references only). Rejected: arena order, which changes when slots are reused, and a file-wide sort by ID, which would put every vertex first and make a face's entities far from the face.
  Revisit: if two bodies with equal IDs and links must give equal files whatever their creation order, canonicalise by traversal from the lowest face ID instead of using IDs at all.
- A shell is open when all its faces lie on one surface that cannot enclose a volume alone (a plane or a cylinder), and is then a `SHELL_BASED_SURFACE_MODEL` on an `OPEN_SHELL`; otherwise a `MANIFOLD_SOLID_BREP`. Rejected: a boundary test, since every edge has two halfedges so no shell here has a boundary; and a signed-volume test, which needs integrals over every surface. The rule is a match with no catch-all, so adding a sphere or torus stops compilation until its case is decided. design.md says "closed" without saying how the halfedge structure shows it; this is the reading taken.
  Revisit: when a one-sided open shell can be built, or a surface that closes on itself exists (sphere, torus): use a real boundary test, then.
- Both faces of a two-sided sheet are written, each with its own `same_sense`. Rejected: writing only the front face, which is what most readers expect of an open shell, but loses the back face and would import as a different body.
  Revisit: if readers reject coincident faces in an `OPEN_SHELL`.
- An open body is a `MANIFOLD_SURFACE_SHAPE_REPRESENTATION` and a closed one an `ADVANCED_BREP_SHAPE_REPRESENTATION`, since the latter's items are limited to solids. Not checked against a reader.
  Revisit: if a reader wants `SHAPE_REPRESENTATION` for surface models.
- Shapes are read through their records, only in `step/src/shapes.rs`, so task 23a moves one module. A shape with no record is `ExportError::NoRecord`, naming the edge or face that holds it. Rejected: skipping it, which would write a file with a hole in it. A body with no shell, or several, is refused too; voids have no mapping yet.
  Revisit: when voids matter, `MANIFOLD_SOLID_BREP` becomes `BREP_WITH_VOIDS` for extra shells.
- `ExportOptions` carries the time stamp and the uncertainty, so output is reproducible and the exporter reads no clock. Entities have no per-entity tolerance yet, so there is nothing to take the largest of (task 34's rule).
  Revisit: when per-entity tolerances exist, pass them through `context_uncertainty`.
- `StableId::get()` is added to `topology`. Rejected: reading the number out of `Debug` output.
- One `PLANE` or `CYLINDRICAL_SURFACE` entity per face, even where faces share a surface. Rejected for now: sharing by pointer, which saves a few lines and adds an identity rule.
  Revisit: if files with many faces on one surface grow large.
- Negative zero is written as `0.0` in points and directions. It is a rounding artefact of frames, and made golden files differ for no reason.

## PR #82 — 2026-12-12

Task 36, the Part 21 reader. Written from the Part 21 grammar and this crate's writer; no other parser was read.
- The reader reuses `Value`. A `Reference` holds an `InstanceId`, which the reader builds with the crate-private constructor; the public API still has no way to make one, so ids from a file and from a writer are the same type. Rejected: a separate reader value type with a plain `u32` reference, which would need a conversion to feed task 37's output back through the writer and duplicates every other variant.
  Revisit: if task 37 needs references that survive a rename of instance numbers; give `RawInstance` a map then.
- Result is untyped: `Part21File { header: Vec<RawEntity>, instances: Vec<RawInstance> }`, with `RawInstance` carrying `parts`, a `complex` flag, and the `#`'s line and column. Header entities are kept untyped too, found by `header_entity(keyword)`. Rejected: typed `FILE_NAME` and friends, which is AP242 meaning the task says to leave out, and would reject files whose headers are slightly off before an importer can say what it wants. A complex instance of one part keeps `complex: true`, since the writer can write one.
  Revisit: task 37 may want typed header accessors; add them on top of `header_entity` there.
- Strings decode the inverse of `encode_string`: `''`, `\\`, `\X\hh`, `\X2\...\X0\`, `\X4\...\X0\`. Also accepted: `\S\c` (read as ISO 8859-1 shifted up 128), `\PA\` (the default page, no effect), a UTF-16 surrogate pair inside `\X2\`, lower-case hex digits and raw UTF-8. Rejected by name with `UnsupportedDirective`: `\PB\` to `\PI\`, which switch code pages. Everything else after a backslash, a lone surrogate, a value above U+10FFFF and a control character are errors. A line end inside a string is `UnterminatedString`, at the opening quote. Rejected: guessing code pages (wrong text, silently), and rejecting `\S\` (other writers use it for Latin-1).
  Revisit: if a real file needs another code page, add the table for that page then.
- Reals follow the Part 21 grammar exactly: a digit, a `.`, optional digits, an optional upper-case `E` with sign and digits. `1E5`, `.5` and `1.5e3` are errors. The text goes to `f64::from_str`, which rounds correctly, so `encode_real` output reads back bit-exact (the property test covers -0.0, subnormals, `f64::MAX`, every power of two and ten). A real that overflows is `RealOutOfRange`; one that underflows reads as zero. Integers outside `i64` are `IntegerOverflow`. Rejected: accepting the looser forms other writers emit, which would make the reader's grammar differ from the writer's.
  Revisit: if a file in the wild uses `.5` or `1e5`, loosen the grammar with a test per form.
- Keywords and enumeration names are upper case only, with an optional `!` on keywords, as the writer checks. Instance numbers must fit `u32`; `#0` is accepted. Only `DATA;` is read: `DATA(...)`, a second `DATA`, `ANCHOR`, `REFERENCE` and `SIGNATURE` are `UnsupportedSection`. A reference in the header is an error. Forward references are fine; a reference to an undefined instance is `DanglingReference` at the reference, checked after the syntax, so a syntax error later in the file is reported first.
  Revisit: edition 3 sections when a file needs them.
- Robustness: values nest at most `ReadLimits::max_nesting_depth` (default 64), with a hard cap of 128 that applies whatever the caller passes, because a debug build overflowed a 2 MiB stack between 500 and 750 levels. The whole input is held in memory and must be at most `max_input_bytes` (default 256 MiB) bytes. Rejected: streaming, since references may point forward and the result is an in-memory model anyway, so a stream would still hold everything; and unbounded recursion with a bigger stack.
  Revisit: if files over the limit matter, a first pass could index instances and parse them lazily.
- `ReadError { kind, line, column, offset }`. Lines end at `\n` (so CRLF files count the same) and columns count bytes, from 1; columns in characters would make every instance's position a scan of its line. Instance positions are tracked in one pass, and an error's line is found by counting once, on the failure path.
  Revisit: if editors need character columns, convert from `offset` and the text on demand.
- The malformed corpus, the golden file and the round trip are tests. Task 35's golden files do not exist on this branch, so the round trip reads `context_only.stp` and anything the writer writes. Follow-up for task 37: read task 35's golden files back with this reader once they land.

## PR #84 — 2026-12-12

Task 24, `nurbs`: knot vectors, curve points, basis values.
- Control points and weights are stored as a pair. Rejected: pre-multiplied points, whose positions cannot be read back exactly. De Boor runs in affine form (convex blends of points, weights tracked beside them), so an end parameter returns its control point bit for bit and no weighted sum overflows.
  Revisit: if profiling shows the affine step is slower than the homogeneous one; benchmark before changing, since exact ends would be lost.
- Weights are strictly positive and finite. Rejected: any sign, since a negative weight takes the curve outside its control points and breaks bounding boxes. Weights are not bounded above or below otherwise; if their sum underflows at evaluation, `point_at` returns `Overflow`.
  Revisit: if fitting or STEP import needs a weight-ratio limit.
- Knots are a flat `Vec<f64>`, kept as given, compared exactly, never rescaled. Rejected: rescaling to [0, 1], which breaks a p-curve sharing its edge's parameter. Interior multiplicity is at most the degree, so a curve is always continuous. A knot at the last parameter belongs to the last non-empty span; every other knot to the span on its right.
  Revisit: if a task needs a discontinuous curve, which would be modelled as two curves.
- Clamped ends only, and unclamped input is refused with `NotClamped`, not converted. Rejected: converting in `KnotVector::new`, which needs knot insertion and the control points, so it is not a knot-vector operation. Conversion is already task 26.
  Revisit: task 26 adds a `NurbsCurve` constructor that takes unclamped knots and inserts into them.
- Degree is 1 to 25. Rejected: degree 0, a piecewise-constant curve that is not continuous; and a higher limit, since 25 is what OpenCascade allows and de Boor keeps its scratch arrays on the stack at that size.
  Revisit: if a caller needs more than 25.
- Knot magnitude is at most 2^20 (about 1.05e6), inclusive. `MAX_ANGLE` covers angles only, and a spline parameter is often a length: this fits arc length over a model of 1 km in millimetres, and a knot is then resolved to better than 3e-10. Rejected: no bound, which lets a parameter be stored too coarsely for a p-curve to follow its edge.
  Revisit: if models larger than a kilometre need arc-length parameters.
- `NurbsError` is the crate's own enum. Rejected: reusing `GeometryError`, whose variants (radius, angle, direction) do not describe knots and which would grow a variant per spline fault. Task 25 converts to `GeometryError` where it implements `Curve`.
  Revisit: task 25, if the conversion turns out lossy.
- Dimension: this PR has the 3D `NurbsCurve` on `Point3` only; de Boor itself is a private function generic over the dimension, so task 25's `NurbsCurve2` shares it. Rejected: a public generic curve (design.md), and a 2D type now, which would be unused code.
  Revisit: task 25.
- Basis functions are returned as `BasisValues { span, values }`, the `degree + 1` non-zero ones, by the recurrence in The NURBS Book (A2.2). Rejected: a full-length vector with zeros, which costs memory proportional to the control points for every parameter. They are not used to evaluate points.
  Revisit: if fitting wants the full row; build it from `first()` and `values`.
- The test uses a looser bound (1e-13, not 1e-14) for the rational arc at 3.13 rad, where the middle weight is cos(1.565), about 1/1000. De Boor in affine form measured about 1e-14 near 3.14; an arc closer to pi is worse conditioned by construction.
  Revisit: if task 25 finds the arc's derivatives need a tighter evaluation near pi.
- `KnotVector` stores its domain when it is built, where an empty domain is refused as `NotClamped`. Rejected: building it on each `domain()` call with a fallback range, which would return a wrong domain silently if the clamping check ever changed.

## PR #85 — 2026-12-12

Task 22.
- The step is `1e-5` of the length of each smooth piece's parameter range, and the limit is 16 times (rounding bound + truncation), both from the error model written at the top of `crates/shape-checks/src/lib.rs`: truncation `h^2 |f'''| / 6`, rounding `eps (|f| + |x| |f'|) / h`. Rejected: a fixed absolute step and limit (`1e-5`, `1e-6`), which at 1e-3 mm accept an error of a thousandth of the derivative and at 1e4 mm reject a correct shape.
  Revisit: if a shape with many turns on one piece fails for truncation; split it at its turns by listing breaks, or lower `STEP_REL`.
- Truncation is measured, as a third of the difference between the same difference at steps `h` and `2h`, and capped at `1e-8` of the largest difference on the piece. Rejected: using the measure uncapped, which let a missing break widen the limit enough to hide the jump it was meant to catch (tests show an unlisted `C'''` jump is rejected at every size). Also rejected: estimating `|f'''|` from the shape's next derivative, which a shape stopping at the minimum order 2 does not have.
  Revisit: if the cap makes a legitimate sharply curved piece fail; raise it only with a test that an unlisted jump of that size is still caught.
- Each piece is checked with one-sided stencils inside it, taking every value from the side that stays in the piece (`derivatives_from`). Rejected: skipping samples near a knot, which would leave exactly the points where splines go wrong unchecked.
  Revisit: if a shape's `derivatives_from` is wrong only near a knot in a way a sample at the knot and its neighbouring floats cannot see; add samples at fractions of `h` from the knot.
- The checks live in the unpublished crate `shape-checks`, which depends on `geometry`, while `geometry`'s tests depend on it back as a dev-dependency. Cargo allows this cycle, and the tests link the one `geometry` library. Rejected: a module copied into each crate's tests, which `nurbs` would have to copy again.
  Revisit: if the cycle breaks a build tool (cargo-deny, a publish step); put the shapes' `Curve` and `Surface` traits in their own crate and have both depend on it.
- Each check has a `*_fault` form returning the first fault, and the panicking form calls it. Rejected: `#[should_panic]` or `catch_unwind` for testing the checks, which the repository's rules forbid or which would hide an unrelated panic.
  Revisit: if the fault strings are wanted as a structured type, so tests can match on the kind of fault.

## PR #87 — 2026-12-12

Task 30, the `fit` crate: tolerance, parameters, solver and checks. Written from Lee (1989), Golub and Van Loan, Lawson and Hanson, and de Boor; no other kernel's code was read.
- `fit` depends on `geometry` and `nurbs` only, as design.md's crate layout has it. Rejected: the solver as a module of `nurbs`, which design.md keeps out of the evaluation core.
- `FitTolerance` is its own type: a distance, finite and strictly positive (zero refused, the smallest subnormal accepted), with no default. Rejected: reusing `Tolerance`, since how closely a fit follows its data and when two points coincide are different concerns; and a default value, which no caller has asked for yet.
  Revisit: when fits build edges, whether a fit tolerance below the model's linear tolerance should be refused.
- Parameterization is one exponent `a`, `0 <= a <= 1` with both ends included and `-0.0` read as 0, with presets uniform, centripetal and chord length; the default is centripetal. Rejected: chord length as the default, which overshot uneven data by 424% in the phase 3 research against 6% for centripetal; and an enum of the three presets, which would shut out the exponents between them. The presets use `1`, `sqrt` and the length itself rather than `powf`, so they are exact or correctly rounded.
  Revisit: if a caller needs an exponent above 1.
- Parameters run from exactly 0 to exactly 1 and increase strictly. A point equal to the one before it is `RepeatedPoint` for every exponent, uniform included; a step lost to rounding beside the total (steps 1 and 1e-20 by chord length) is `CoincidentParameters`. Rejected: skipping repeats, which would change which caller index each parameter belongs to; allowing them under uniform, which puts a corner in the curve where the data has none; and returning equal parameters, which make interpolation singular later instead of failing here. Non-consecutive repeats (a closed loop) are fine.
  Revisit: if real data needs repeats dropped; return the kept indices with the parameters then.
- 2D and 3D are two methods, `parameters` and `parameters_2d`, over one private function. Rejected: a public point trait over both, which is more API for two callers.
- The solver rotates each row into a banded `R` as it is added, by Givens rotations, so memory is `columns * bandwidth` and a row costs `O(bandwidth^2)`. Rows must arrive in order of their first column, which a B-spline fit with sorted parameters gives; then no row reaches past the band and each is absorbed in `bandwidth` steps. Rejected: normal equations, which on rows `S V^T` with singular values 1 and 1e-8 gave 20% coefficient error against 4e-16 for QR (measured; the plan's research had 27% against 1e-8); Householder QR on the stored matrix, whose memory grows with the data; and unsorted rows, which fill `R` beyond the band.
  Revisit: if a caller cannot produce rows in order; sort them in the solver then.
- `K` right-hand sides, one per coordinate, solved together as `[f64; K]`. Rejected: one solve per coordinate, which repeats every rotation.
- Rank check: `min |R_ii| / max |R_ii|` strictly below `1e-12` is `RankDeficient`, naming the column with the smallest `|R_ii|`; exactly `1e-12` passes. It is tested exactly at, one ulp under and one ulp over the threshold on diagonal matrices, and 1e-6 relative either side on rotated ones, all with known singular values. Rejected: a condition estimate, which this ratio only bounds from one side (it is never below `1 / cond`, but can be far above it).
  Revisit: if a fit passes the check with wrong coefficients; add an incremental condition estimate (enhancements.md).
- Schoenberg-Whitney: basis `j` is non-zero strictly inside `(knots[j], knots[j+p+1])`, plus the first function at the start and the last at the end. Each function takes the earliest unused parameter in its support, strictly greater than the previous match, since equal parameters give equal rows. The first function without one is reported. Rejected: "every span has data", which tests show is neither necessary nor sufficient; and the rank test itself, which costs a solve and cannot name the function. The greedy check agreed with the solver's rank check on all 8192 subsets of a 13-point grid, for three knot vectors.
  Revisit: if the two ever disagree on real data.
- Measured accuracy: rows `Q S` with singular values 1 and 1e-8, relative coefficient error 5e-9 (tested below 2.2e-6); rows `S V^T`, 4e-16 (tested below 2.2e-8). On a cubic fit whose last functions see data only in `[1 - g, 1]`, QR's error was 6e-11 at `g = 1e-6` and 1.3e-7 at `g = 1e-9` (ratio 1.4e-8), with normal equations 1 to 13 times worse; that consistent data did not show the large gap.

## PR #88 — 2026-12-12

Task 25, `nurbs`: rational derivatives, `impl Curve` and `impl Curve2`, `NurbsCurve2`.
- `NurbsCurve2` is a separate public type; it and `NurbsCurve` each wrap a private `Core<P, N>` holding knots, points and weights, so checks, de Boor and derivatives exist once. Rejected: one generic public type, which would let a parameter-space curve pass for a model-space one; a doctest that fails to compile shows a `NurbsCurve2` is not a `Curve`.
  Revisit: if a third dimension is wanted (a 4D homogeneous form for export, say); it is another `Coords` impl, still private.
- Rational derivatives use the quotient-rule recurrence on the homogeneous curve, to `MAX_DERIVATIVE_ORDER` (16) for every degree. The homogeneous derivatives come from differenced control points, evaluated with lower-degree basis values. Rejected: a degree-based cap, since rational derivatives do not vanish above the degree. Measured against exact rational arithmetic on the same data, every order to 16 on the arc is within 8e-15; at a weight ratio of 1:1e4, order 2 is within 7.4e-16 of the closed form.
  Revisit: if a caller needs a derivative of a high-degree curve faster than O(p^2 + order^2) per call.
- Before forming the homogeneous points, the local weights are divided by their largest and the local points are taken relative to the first. Neither changes a derivative. Rejected: the stored weights and points as they are, whose products can overflow or underflow where the curve itself is fine.
  Revisit: if a test finds a curve whose derivatives differ measurably between the two.
- The point reported with derivatives is always de Boor's, from the span `find_span` picks, so it matches `evaluate` bit for bit from either side; only the derivatives use the requested side's span. Rejected: the point from the homogeneous form or from the sided span, which differ from `evaluate` by rounding and fail the contract's exact check.
  Revisit: none expected; the curve is continuous.
- Every distinct interior knot is a break, whatever its multiplicity. `Before` at a knot uses the span ending there. Rejected: testing whether a knot is removable and leaving it out, which makes the break list depend on a tolerance.
  Revisit: if many removable knots make break-driven work slow; remove them at import (enhancements.md).
- `NurbsError` reaches `GeometryError` through a private `EvalError` with two variants, out of domain and overflow, the only failures evaluation has; it converts losslessly into both public errors. Rejected: `impl From<NurbsError> for GeometryError`, which would have to map construction faults (knots, weights, counts) to variants that do not describe them, or add spline variants to `GeometryError`.
  Revisit: if a trait method ever needs to report a construction fault, add a `GeometryError` variant then.
- `NurbsCurve::bounding_box` is the box of the control points, which holds the curve because weights are positive. Rejected: sampling, which can miss an extreme; and an exact box from Bezier pieces, which needs task 26's knot insertion.
  Revisit: task 26 (enhancements.md).
- The shape checks run to order 6 on NURBS curves. Rejected: order 8 or more, where on short rational pieces the finite difference is less accurate (1.8e-7) than the derivative it checks (1.5e-15 from exact). Higher orders are tested against closed forms.
  Revisit: if `shape-checks` gains a higher-order stencil.

## PR #89 — 2026-12-12

Task 37, importing analytic bodies. Written from ISO 10303-42's entity definitions and this crate's exporter; no other reader was read.
- **Import tolerance value:** 1e-4 mm linear (`IMPORT_LINEAR_TOLERANCE_MM`), ten times the kernel's, with the kernel's angular tolerance; the caller may pass another in `ImportOptions`. Rejected: the file's `UNCERTAINTY_MEASURE_WITH_UNIT`, which is the writer's claim, not a margin for dirty input (our own files say 1e-5, the kernel's precision, so reading it would remove the looser door design.md asks for); and the larger of the two, which makes the boundary depend on each file. 1e-4 is the default design.md cites from OpenCascade's reader.
  Revisit: if real files need it, take the larger of the option and the file's uncertainty, in `import_body`; cheap.
- **How it is stored:** once for the whole body, returned as `ImportedBody::tolerance`; every curve and surface is built with it and the body is validated at it. Entities get no tolerance field. Rejected: a per-entity tolerance on vertices and edges (Tier 2 as design.md describes), since nothing reads one yet (`validate()` takes a single tolerance) and it changes topology's entity types and records. This deviates from design.md's "imported entities keep that looser value as their own".
  Revisit: when imported and kernel-built geometry meet (Booleans), add Tier 2 per-entity tolerances; that changes the entity types, records and `validate()`. See enhancements.md.
- **Gaps** are accepted strictly under the tolerance (`<`), as coincidence is. A vertex is compared with the point where its edge's curve is trimmed for it, exactly (`coincides_with`); the curve is trimmed where its vertex projects, and the vertex is kept where the file puts it. A curve against a surface is compared in `f64`, as tolerant modelling: the farthest its trimmed part can be, in closed form (exact for a line on a plane, a bound otherwise). Rejected: snapping vertices onto curves, which is repair.
  Revisit: if a bound proves too loose on a cylinder, replace it with the exact distance in `import/gaps.rs`.
- **Stable IDs** are restored from `rcad:<n>` names when every entity of the body has one, no two are the same, and the given `IdSource` has given out none of them (all above `IdSource::last()`); otherwise every entity gets a fresh ID, and `ImportedBody::ids` says which. Rejected: always fresh IDs, which would make STEP useless as persistence (PR #81's reason for writing them); restoring a mix of named and fresh, which gives a partly edited file an identity rule nobody asked for; and restoring into a source that may have given those IDs out, which can give two entities of one model one ID.
  Revisit: if foreign tools keep some of our names, restore those and give fresh IDs above them; in `import/assemble.rs`.
- The body is built as a `BodyRecord` passed to `Body::from_record`. Rejected: Euler operators, which would need the order of construction recovered from the file; and a new building API in topology. Topology gains only `StableId::new`, `IdSource::last` and a public `IdSource::next_id`.
  Revisit: if `from_record`'s faults must name their entity, have `LoadError::Invalid` carry stable IDs.
- Records are touched in `import/assemble.rs` only (and `shapes.rs` for export), so task 23a moves those two.
- P-curves share their edge's parameter. On a plane, a line maps to a `Line2` and a circle to a `Circle2`, anticlockwise when its axis faces the plane's normal. On a cylinder, a line along the axis maps to `u` fixed and a circle about it to `v` fixed, running with `u` when its axis faces the cylinder's; each p-curve of a loop is moved by whole turns to start where the one before it ended, the first starting at its vertex's angle in (-π, π], so a seam's two sides come out a turn apart without being found as a seam. Rejected: finding seams explicitly, which needs the same walk and more cases.
  Revisit: if a face just over a full turn fails `Cylinder::new` (enhancements.md).
- Surface domains are the smallest rectangle round the face's p-curves (a circle bounded as a whole circle), widened by the linear tolerance in millimetres; a cylinder's angle is not widened, so a full turn stays one. Rejected: unbounded or very large domains, which `Plane` cannot hold and would make `u` range checks meaningless.
  Revisit: if a later operation needs the surface to reach past the face; widen at that operation.
- Root: the one `MANIFOLD_SOLID_BREP` (on a `CLOSED_SHELL`) or `SHELL_BASED_SURFACE_MODEL` (on one `OPEN_SHELL` or `CLOSED_SHELL`), so both forms PR #81 writes import. Other bodies (`BREP_WITH_VOIDS`, `FACETED_BREP`, ...) are refused by name. The length unit of the representation holding the body must be the millimetre; other units are refused, not converted.
  Revisit: convert lengths when a real file in another unit arrives, in `import/model.rs`.
- Also accepted, since they write the same body: `EDGE_CURVE` with `same_sense` false, a bound with orientation false, one plain `FACE_BOUND` as a face's outer bound, integers where reals are meant.
- "Equal body" in the round-trip test: under the same stable IDs, the same entities of each kind; every link the same (outgoing halfedges and loops' first halfedges compared by what they must satisfy, since any of several is right); vertex positions bit for bit; curves, p-curves and surface frames and radii within 1e-12; surface domains not compared, since the file has none, but every p-curve end lies in its surface's domain.
- usage.md's Reading STEP example cannot run as a `topology` doctest, so it is a `text` block there and runs from the `step` crate docs; `tests/usage.rs` keeps the copies equal. Rejected: an `ignore` block, which shows as a skipped test.

Edit (2026-12-12): The full-turn Revisit was met (stress test of aa7f2c2), and `$` placement axes are now read; see PR #92.

## PR #90 — 2026-12-12

Fixes from a stress test of aa7f2c2: tiny weights in `point_at`, oversized solver shapes, two mutation-test gaps.
- De Boor keeps its step as written while the smallest local weight is at least 2^-500; below that, local weights are divided by their largest and each step is formed from its two weights divided by the larger (a step with both at 0 takes `beta = alpha`). Rejected: always scaling, which changed bits for ordinary weights (the hybrid matched the old code bit for bit on 814k points, weights 1e-100 to 1e100); and rejecting small weights at construction, since the curve is well defined.
  Revisit: if weights below 2^-500 matter for speed, or a test finds a curve where the two paths differ visibly at the threshold.
- `BandedLeastSquares::new` returns a new `FitError::ShapeTooLarge` when `columns * bandwidth` overflows or `try_reserve_exact` refuses either buffer. Rejected: reusing `InvalidShape`, which says zero and would hide a different fault; and a fixed size cap, which would be arbitrary.
  Revisit: if memory is over-committed so that a huge request is granted and then fails on first touch.
- The `Side::Before` first-knot guard in `span_from` cannot be reached through the public API, since `checked_derivatives` refuses that side with `SideOutOfDomain` first; it is tested inline in `knots.rs`, and the public refusal is tested in `first_knot.rs`. Rejected: removing the guard, which would leave `span_from` wrong for any later caller.
  Revisit: if `span_from` gains a caller that does not check the side.
- `RankDeficient` names the first column among tied smallest diagonals (`<`, not `<=`); documented and pinned.
  Revisit: none expected.

Edit (2026-12-12): dividing the local weights by their largest was wrong: a weight that divides to 0 can still decide the point where the largest one's basis function is 0 or tiny. PR #93 replaces it; the 2^-500 threshold and the arithmetic above it stay.

## PR #91 — 2026-12-12
- Coincidence transitivity is checked once per distinct position (equal positions have equal neighbours, so the first vertex there is the one named), and a neighbour of a position already found transitive passes exactly when it has as many neighbours, which needs no pairwise check. Positions checked pair by pair are pairwise at least the tolerance apart, so at most 27 cover any point and the cost is O(n + candidate pairs), plus one quadratic check at the fault. Every decision is still `coincides_with`; no candidate list is kept, so memory is O(n).
- Rejected: union-find components with an edge count per component, which still stores every coincident pair and needs this search anyway to name the same vertex; comparing against one representative per component, which is unsound because coincidence is not transitive; an `f64` diameter test that accepts a cluster without pairwise checks, which could change an answer near the tolerance.
- Revisit: if dense clusters of distinct vertices matter (still quadratic, see enhancements.md), with an exactly decided diameter bound per cluster.

## PR #92 — 2026-12-12

Fixes for STEP import bugs 1 and 2 of the stress test of aa7f2c2. Written from ISO 10303-42's `build_axes`/`first_proj_axis` and this crate's code; no other reader was read.
- **"Full turn within tolerance" as an angle:** the linear tolerance over the cylinder's radius, so a face accepted is one that overlaps itself by an arc strictly under the linear tolerance (`<`, as gaps are); a span of a turn plus that angle or more is refused by `Cylinder::new` as before. Rejected: the angular tolerance (1e-11 rad), which is for directions, and would refuse a seam vertex 1e-6 mm off at radius 1 that the gap check accepts. A span within it of a full turn gets a domain of exactly one turn, and p-curves ending past it are moved back.
  Revisit: if a cylinder of radius near the tolerance needs this, cap the angle (it grows as the radius shrinks).
- **Seam and rim parameters agree:** in the walk round each loop, a p-curve starting within that angle of where the one before ended is moved to start there, a seam line exactly. Rejected: only clamping the span at the end, which leaves the seam and rims meeting up to the tolerance apart in `u`.
  Revisit: if loops with junctions under the tolerance but drift over it in total appear; they are refused today.
- **Circle angles on a 2^-47 rad grid** (trim angles and the rim p-curve's `u` origin): a full circle's p-curve then spans exactly `TAU` in `f64`, and a one-turn domain starting on the grid holds it. Rejected: nudging p-curves by units in the last place, tried and found to fail in the moved-cylinder sweep where a circle's computed span is half a unit over `TAU`; and loosening `Cylinder::new`'s exact full-turn check, already rejected in PRs #4 and #44. The rounding moves a point by under 4e-15 rad times the radius.
  Revisit: if an angle past 32 rad must be exact, since sums on the grid stop being exact there.
- **Omitted placement axes:** `$` axis means +z; `$` reference direction means +x, or +y when the normalized axis is exactly ±x, with its part along the axis removed and normalized, as ISO 10303-42's `first_proj_axis` does (read on the STEP Tools AIM pages). A given reference direction is used as before, not projected. Rejected: refusing `$`, which turns valid files away, and taking +x for every axis, which fails when the axis is along x.
  Revisit: if a file gives a reference direction not square to its axis, project it as the standard does.
- The moved-cylinder round trip compares frames within 1e-12, not re-exported text, since the exporter writes each frame's axes as the kernel normalized them, which can differ from the file in the last place.

Edit (2026-12-12): the default for an omitted reference direction is replaced in PR #94 by the kernel's own rule. The code described here followed the steps of a function in ISO 10303-42, and no licence for that use had been checked.

## PR #93 — 2026-12-12

NURBS weights further apart than an `f64` ratio can hold, from a stress test of c8c4d0b.
- Below the 2^-500 threshold, de Boor's step carries weights as a mantissa and an integer exponent. Rejected: dividing by the largest (PR #90), which loses weights that decide the point; scaling by a power of two, which still can't hold a subnormal and a near-`MAX` weight at once; and refusing uneven weights at construction, since the curve is well defined.
  Revisit: if such weights matter for speed; the change stays inside `deboor.rs`.
- Derivatives return `Overflow` when the weight sum is under 2^-969 of the largest local weight (`<`), where subnormal rounding could reach the answer. Rejected: leaving it to a non-finite result, which let wrong numbers through; and the wide exponent for derivatives too, for weights no operation makes.
  Revisit: if a real curve hits the limit (see enhancements.md); the change would be in `Core::derivatives`.

Edit (2026-12-12): the 2^-969 limit does not make every derivative sure. High orders over a long parameter span can still be wrong without an error for weights over about 250 decades apart (PR #96, enhancements.md).

Edit (2026-12-12): derivatives now use the wide exponent too, and the 2^-969 limit is gone (PR #99).

## PR #94 — 2026-12-12

- A placement that omits its reference direction gets the cross product of the coordinate axis least aligned with its axis (the last of equals) and the axis. It is our own choice: planes, cylinders and circles have the same shape whichever direction is picked. Rejected: the standard's own default, implemented before from its published function, because no licence for that use had been checked; and refusing `$`, which turns valid files away.
  Revisit: when import gains ellipses or another shape that is not round about its axis, which needs the format's own default from a source whose terms allow it (see enhancements.md). The change is one function in `import/model.rs`.

## PR #95 — 2026-12-12

- The three corners where `point_at` is still off at extreme weights, parameters or coordinates are recorded as limits (see enhancements.md). Rejected: forming both shares of a span from their own differences on the fast path, which changes the bits of ordinary results for an error of an ulp of the parameter; and carrying the place in the span as a wide number, for inputs far outside the model range.
  Revisit: if a real curve has weights over about 1e6 apart and is evaluated right beside a knot.
- `shape-checks` probes the end of a range as `end()` itself and clamps the fractions before it. Rejected: letting shapes accept a parameter an ulp past their domain, which would loosen an exact contract to suit a test helper.
  Revisit: if a shape's domain stops being exact at its ends.

## PR #96 — 2026-12-12

- Wrong high-order derivatives for weights over about 250 decades apart are recorded as a limit. Rejected: carrying the derivative sums with a wide exponent, for weights no operation makes; and refusing each order that underflows, which also refuses some that are right today.
  Revisit: if a real curve has such weights, or derivatives of order 5 and up are used on imported curves.
- The whole-turn shift of a hole in a cylinder face stays untested. Rejected: building a holed cylinder for it now, which no operation makes yet.
  Revisit: when an operation or an imported file gives a cylinder face a hole.

Edit (2026-12-12): the wrong high-order derivatives are fixed in PR #99, not left as a limit.

Edit (2026-12-12): a hole in a cylinder face is now tested (PR #100), since other systems' files have them whether or not an operation here makes them.

## PR #99 — 2026-12-12

- Derivatives run on numbers with a separate exponent where the local weights are over 2^100 apart, or where `f64` overflows on the way. Rejected: keeping the 2^-969 limit, which let wrong answers through; refusing each order that underflows, which also refuses right ones; and wide numbers for every curve, which are slower for no gain.
  Revisit: if the switch at 2^-100 shows up in a profile; it is one constant in `nurbs/src/shared.rs`.
- The derivative steps are written once over a private trait with two implementations, `f64` and `Wide`. Rejected: a second copy of the steps, as points have, since these are long and the copies could drift apart.

## PR #100 — 2026-12-12

- The test files are built from the golden cylinder by editing its text. Rejected: a new golden file, which would fix one position of the hole, where the risk is in how the position relates to the seam; and building the body with Euler operators and exporting it, which would test import only against our own exporter.

## PR #102 — 2026-12-12

Task 23a. `records` recognises a shape by downcasting through `as_any()` to the types it knows; each of `Curve`, `Curve2` and `Surface` has a required `as_any(&self) -> &dyn Any`, and a shape `records` does not know has no record. Rejected: a visitor trait, where each shape calls back into a visitor with its own data. It would need a visitor trait per shape trait in `geometry`, and every shape would write a method that only forwards its fields. It is also open the other way round: a shape outside the crate could implement the visitor and make a record, which breaks the closed record enums that PR #33 chose. Downcasting keeps `geometry` free of records, and a new shape is one more `downcast_ref` arm in `records`.
- Consequence: a shape must be `'static`, and a wrapper shape can present another type through `as_any` (the winding test's `Segment2` does). Rejected: a default `as_any`, which cannot return `self` for an unsized implementor, and would let a shape silently have no record by forgetting it.
- Shapes gained public accessors, so that `records` reads what it needs without `geometry` knowing about records. Rejected: a `pub(crate)` or hidden path, which `nurbs` could not use either.
- `topology` does not re-export the record types. design.md says only that it "saves bodies through `records`", and callers that build a `BodyRecord` by hand need `records` anyway.
Revisit: task 28 adds the NURBS arms to `of` and `build`; if arms for unknown-type chains grow slow or long, a registry of downcasters in `records` could replace the `if let` chain without changing the public API.

## PR #103 — 2026-12-12

Design decisions for the work before and through phases 4 and 5, and the features phase. The owner accepted them; the wording of design.md and plan.md is approved separately. Details are in docs/drafts/.
- **Goal:** at least comparable to other kernels, open ones above all, with correctness still first. A typed error for an unsupported case is a stage, and names the task that lifts it. Rejected: permanent refusals.
  Revisit: per case, when its task is planned.
- **Plan size:** plan.md takes 23a, the body-kind tasks and phase 4's first version with what it waits for. Rejected: adding every drafted task now, since later sizes depend on code that doesn't exist.
  Revisit: at the end of each phase.
- **Extrude and revolve keep exact shapes** where the type exists: planes and cylinders now, more as surfaces are added. Rejected: always NURBS, one code path but a box would lose its planes.
  Revisit: if the special cases multiply; the change is in the construction code only.
- **A revolved profile mixing lines and splines** keeps the cylinder and fits the shared edge's p-curve on the spline side. Rejected: making the whole revolution NURBS.
  Revisit: if fitted p-curves prove too loose there.
- **A collapsed loft side** is a marker on the loop corner, which the winding check follows. Rejected: a zero-area face, and an edge with no twin; and skipping the marker, which makes a full sphere's loop degenerate.
  Revisit: costly, since records hold it.
- **Lofts are strict about section counts,** with a helper that splits sections at given points, and later automatic matching whose choice the caller sees. Rejected: guessing inside the loft, which can twist a surface unnoticed.
  Revisit: cheap; the helpers sit on top.
- **Intersection curves** are exact where a closed form exists, else fitted NURBS with the error as the edge's tolerance. Rejected: a procedural curve type, which every algorithm and file format would have to support.
  Revisit: if refinement is needed; the parent faces are recorded, so a curve can be recomputed.
- **Tolerance per vertex and edge,** compared at the larger, growing to about 10 times the tolerance of the model worked on (for an import, the import's). Rejected: measuring from the kernel default, which leaves an imported body no room; and 100 times, which is the guard band itself.
  Revisit: the 10 is provisional until tried on real files.
- **A boolean consumes its operands;** whole faces and edges keep their IDs, and pieces get new ones and record their parents. Rejected: operands that survive, which puts one ID on two live entities (PR #12).
  Revisit: costly once the feature tree binds to IDs.
- **Boolean results are sewn along imprints,** after a short comparison with building shells from known counts. Operands are always validated. Rejected: trusting callers, since the kernel is called over FFI.
  Revisit: after that comparison; validation, if profiles show it matters.
- **Crates:** `construct` and `intersect` do geometry, `kernel` builds bodies. Rejected: everything in `kernel`.
  Revisit: cheap until the crates are published.
- **Formats:** the roadmap leads to AP242, and every new shape must round-trip through it. AP214 is read and written, AP203 read only, STL and 3MF written. Rejected: writing AP203 now, since its required data can't be confirmed from free sources whose terms allow it; IGES; mesh import.
  Revisit: AP203 output when such a source, or a purchase the owner approves, exists.
- **Import repair** is a separate step that reports every change, and strict import stays. Rejected: healing on import, which changes geometry silently; and mesh repair.
  Revisit: if real files need repairs outside its list.
- **A features phase** (chamfers, fillets, offsets, draft, shelling) sits between booleans and the feature tree, and face offsets work on imported bodies. Rejected: after the feature tree, which would have nothing to replay.
  Revisit: its tasks are provisional until phase 5 is done.
- **Basic tessellation and STL come early,** for planes and cylinders, beside phase 4. Rejected: waiting for phase 7, with no way to look at results until then.
  Revisit: if it takes review time that phase 4 needs.
- The merged text for design.md's rendering section is a proposal and not decided here.

Edit (2026-12-13): PR #113 decides the CPU method, the mesh rules and the mesh files for design.md's rendering section. The render layer is still open.

## PR #104 — 2026-12-12

design.md takes the wording for phases 4 and 5, from docs/drafts/design-changes.md, groups 1 to 3.
- Where the draft blocks left an accepted decision unsaid, the text adds it: an imported body's growth limit is measured from its import tolerance, import stores the gap it measured on each entity, a boolean consumes its operands, and a collapsed side is not written to STEP. Rejected: the import tolerance on every entity, which makes every imported edge look as loose as the worst one could be.
  Revisit: the measured gaps, when real files are tried; the change is in STEP import only.
- Every operation returns one shared kind of change report, with one entry for each entity of the result and one fate for each entity of the operands. The owner's choice. Rejected: a report type for each operation, which the feature tree would have to know one by one; and adding the shared one after phase 4 starts, which reopens every operation.
  Revisit: cheap until P4-21 is merged; after that it changes every operation's return type.
- Groups 4 and 5 (import repair, file formats, rendering) are left for their own PR. Rejected: one PR for all five, which is too long to review and mixes in questions still open.

## PR #105 — 2026-12-12

plan.md takes the shared tasks that phase 4's first version waits for, from docs/drafts/tracks.md.
- The tasks keep their draft labels (B1, T1, S3). Rejected: continuing plan.md's numbers, since the drafts refer to these tasks hundreds of times and every reader would need a table to match them.
  Revisit: cheap until tasks are done and cited in merged PRs.
- B7, which replaces the two-sided sheets, goes in although phase 4 doesn't wait for it, so that the body-kind work ends without two ways to store a sheet. Rejected: leaving it in the drafts.
- S6 reads only patches bounded by constant-parameter edges, and fits the p-curve of an edge that runs along one with another parameter, such as a circle shared with a cylinder. Rejected: an exact line there, which is the right path at the wrong parameter; and trimmed patches now, which need phase 5's nearest-point search.
  Revisit: when phase 5 has that search; trimmed patches become a task of their own.

## PR #106 — 2026-12-12

Task 26, first half.
- Knots are inserted one at a time by Boehm's rule (The NURBS Book, ch. 5), with points and weights blended as a pair, as de Boor's step does. Rejected: blending weighted points `w P` and dividing afterwards, which overflows for large coordinates and loses digits for uneven weights; and inserting all copies at once, which saves little at these degrees.
- Each new coordinate and weight is clamped between the two it came from, so a shared coordinate stays exact. Rejected: leaving the rounding, which lets a flat curve leave its plane by an ulp.
- If a new weight would be subnormal, all weights are scaled by 2^52, and if that overflows it is an error. Rejected: rounding the weight, which changes the shape; and always scaling, which changes weights that need no change.
  Revisit: if fitting or STEP import needs a weight-ratio limit.
- A knot at an end of the domain is an error even when inserted 0 times. Rejected: accepting it as no change, which makes the answer depend on the count.

## PR #107 — 2026-12-12

plan.md takes phase 4's tasks from docs/drafts/phase-4.md.
- Only the first version goes in. Rejected: adding the later tasks (`P4-L*`) as well, which depend on code that doesn't exist and can't be sized.
  Revisit: when P4-32 is done.
- P4-21 depends on P6-1, so every operation returns the shared change report from the start. Rejected: adding the report afterwards, which reopens every operation.

## PR #109 — 2026-12-12

plan.md takes phase 5's first version from docs/drafts/phase-5.md, at the owner's request.
- It goes in before phase 4 is done. Rejected: waiting, as plan.md's rule for later phases says. Its first version needs phase 3 and the shared tracks, and at most one task of phase 4.
  Revisit: the sizes, before starting.
- Only stages 0 to 3 go in. Rejected: the later stages too, which need spheres, cones, tori, splines in STEP and real files, and can't be sized yet.
  Revisit: when P5-72 is done.
- The shared tasks T3, G1, G2, M1, S8, S9 and V2 go in with it. Rejected: leaving them in the drafts, where phase 5 would depend on tasks that aren't in the queue.

## PR #112 — 2026-12-13

Task 26, second half.
- Unclamped curves come in through `from_unclamped`, which accepts a knot repeated any number of times at an end or outside the domain, and drops control points with no effect inside it. Rejected: refusing such knots, since ordinary unclamped input has points to drop anyway; and converting in `KnotVector::new`, which has no control points.
- An empty domain there is its own error, `EmptyDomain`. Rejected: `NotClamped`, which tells a caller of the unclamped constructor that the input isn't clamped.
- `restrict` and `from_unclamped` drop control points that don't act on the range before inserting. Rejected: inserting into the whole curve and then cutting, which fails more often for weights far apart.
- `split` inserts once and cuts two copies, so both pieces share the cut point and any weight scaling. Rejected: two calls of `restrict`, which could scale them differently.
- `WeightsTooFarApart` can come from a weight that the cut would drop. Rejected for now: checking only the weights that are kept. It needs a subnormal weight beside one above about `f64::MAX / 2^52`.
  Revisit: if a real file hits it.

## PR #113 — 2026-12-13

The owner accepted the recommendations for the features phase and phases 6 and 7. design.md has the full text.
- **IDs:** a trimmed face is a piece and gets a new ID, even when one piece is left; a moved face keeps its ID. Rejected: keeping the ID of a single piece, since a slightly wider cut would then change the names.
- **Torus:** the tube may reach or pass the ring radius when the domain stays on the outer part. Rejected: refusing it, which refuses ordinary pins; and a spline there. This replaces the rule in G7, G10 and P4-27.
- **Crates:** `blend`, `history`, `tessellate` and `mesh-files`. Rejected: blend surfaces and the tree inside `kernel`, and mesh files inside `tessellate`.
- **Blends** are built from their contact curves. Rejected: booleans with a wedge, which lose precision where surfaces are tangent.
- **Persistent naming:** a reference stores what made the entity, and an unclear one is an error. Rejected: scoring the best match, which can't tell when it is wrong.
- **Steady IDs:** the document gives a known name its old ID back on replay. Rejected: new IDs on every replay, which discard every mesh and selection.
- **Saved document:** its own versioned format that holds the steps. Rejected: the debug JSON, which promises no stability; and STEP, which doesn't carry the steps.
- **Meshing** runs on the CPU in `f64`. Rejected: compute shaders, which work in `f32` and can't share edge points exactly.
  Revisit: if the CPU proves too slow for display.
- **Mesh tolerance** has no default. Rejected: picking one now, which is hard to change later.
- **STL** is an error when `f32` would move a point by more than the limit. Rejected: only reporting it.

## PR #115 — 2026-12-13

Task S2, with PR #114.
- Test bodies have their own crate, `test-bodies`; the owner approved the name. Rejected: a feature of `topology`, which would be public and become a second modelling API; and copies in `examples/shared/`.
- A placement is a `Frame`. Rejected: a type of our own, which rigid transforms (G1) would replace.
- Each builder takes a tolerance. Rejected: always the default one, which makes exact tests at the limits impossible.
- Sizes go up to 1e6 mm. Rejected: no upper limit, since the closed-form facts stop being true of the rounded body.
- The hole is blind. Rejected: loading a body of genus 1 from a record, since these bodies are built with Euler operators only.
  Revisit: when P4-20 adds the genus operator.
- `topology` uses the crate in its tests, and the crate depends on `topology`. Cargo allows this cycle, as it does for `shape-checks`.

## PR #117 — 2026-12-13

Task 31, first half.
- The core fits rows of `K` numbers, and the 2D and 3D functions wrap it. Rejected: a 4D point type or weights in `fit`, which would put rational meaning into a linear problem; and one solve with any number of right-hand sides, which needs a second solver interface.
  Revisit: if a loft's profile shows the repeated work.
- End conditions are met by elimination: they give the control points beside the ends, and only the others are solved for. Rejected: extra equations, which meet them only approximately; and multipliers, which lose the band.
- A derivative is a vector with respect to the parameter. Rejected: a tangent direction and a curvature, which leave the speed to a guess.
- A fixed end carries its own position. Rejected: taking the first data point, since an edge ends at its vertex and not at a noisy sample.
- Data is taken relative to the fixed start, or to the first row if the start is free, so constant columns stay exact. Rejected: the data as given, which keeps them only to rounding; and always the first row, which can touch only fixed control points and then spoils the fit if it is very large.

## PR #118 — 2026-12-13

Task 31, second half.
- Interpolation knots are averages of the parameters, with the end parameters repeated once for each derivative. Rejected: knots at the data with natural or not-a-knot ends, which need a special case for each degree.
- At most `degree - 1` derivatives at an end when the knots are made here, and `degree` when they are given. Rejected: moving a knot that falls on the end, an invented rule with no user.
- A miss above 1e-12 of a column's size is an error. Rejected: trusting the rank check, which passed a cubic that misses by 1e-5; and a limit chosen by the caller, since a miss here is a numerical failure and not a fit error.
  Revisit: if real data of degree 3 to 5 trips it.
- The miss counts the rounding error of its own sum. Rejected: the plain residual, which can cancel to 0 for a curve that misses by 4e-6.
- The degree is never lowered to suit few points. Rejected: lowering it silently.

## PR #119 — 2026-12-13

Task 27, construction and points of surfaces.
- The control net is one flat list, with `v` fastest. Rejected: nested lists, which can be ragged and need an allocation a row; and `u` fastest, where a row in `v` is not one slice.
  Revisit: before surfaces are saved (task 28); after that the order is in files.
- A surface is a struct of its own over shared private functions. Rejected: one generic core for curves and surfaces, since a surface has two knot vectors and exists only in 3D.
- Points are evaluated in `v` and then in `u`, always. Rejected: the cheaper direction first, which would change the bits when degrees are exchanged, for at most a factor of two.
- There is no `control_point(i, j)` yet. Rejected for now: adding it without a caller.

## PR #120 — 2026-12-13

Task B1.
- A halfedge holds one value, `HalfEdgeSide { OnFace { parent_loop, pcurve }, Free }`, private to the crate. Rejected: two `Option` fields, which could disagree; no twin on a boundary edge, which breaks `twin()` for every caller; a loop with no face round the hole, which makes `Loop::face` optional and creates and destroys a loop ID whenever a boundary splits or joins. Also rejected: `Option<OnFace>`, where `None` does not say "free"; and a public enum, which would fix `Arc` in the API when callers need only the two accessors.
  Revisit: if a caller has to match on both accessors at once.
- This changes PR #8's rejection of an optional p-curve only in form: a halfedge on a face still cannot lack one.
- The name is `HalfEdgeSide`, from design.md's "side of an edge with no face on it". Rejected: `Side`, which `geometry` already uses for one-sided derivatives.
- A free halfedge is refused by name, with the new `TopologyError::FreeHalfEdge`, in this PR. Rejected: `StaleHandle`, which is untrue; `expect` or `unreachable!`, a panic that B2 would make reachable from a loaded record.
  Revisit: in B3, if boundary corners need a more specific name.
- `validate_structure()` refuses any free halfedge, with the existing `LoopNotClosed`. Rejected: a new `Fault` for one PR; letting free halfedges pass, which is a rule change in the PR that has none.
  Revisit: B2 replaces it.
- `record()` refuses a free halfedge. Rejected: optional record fields here, which are B2's change and its load errors.
  Revisit: B2 removes the refusal.
- `from_record` builds each halfedge `OnFace` with a stand-in loop, not `Free`, so a bad p-curve is still reported before an unknown ID.
- Prior art: Parasolid attaches SP-curves to fins (PR #8); nothing else was consulted.

Edit (2026-12-13): B2 keeps the one private `HalfEdgeSide` in memory. Only the record has two `Option`s, because the JSON of a halfedge on a face had to stay the same, and loading checks that they agree. `from_record` now builds a free halfedge `Free`, with no stand-in loop, and checks the side before it builds the p-curve. `record()` no longer refuses a free halfedge.

## PR #121 — 2026-12-13

Task 27, partials, normal and `Surface` for surfaces.
- The partials are taken relative to the control point with the largest share `N_i M_j w_ij`. Rejected: the first point, as curves do; the largest basis product without the weight, which has larger errors with uneven weights; and the evaluated point, which is rounded, so a collapsed side would no longer give exact zeros.
  Revisit: if curves want it too, since it changes their bits (enhancements.md).
- The weights are divided by the largest that acts, so a common factor changes no bit. Rejected: using them as given.
- `normal` refuses only an exact zero partial or a sine of 16 EPSILON or less; the trait's default `checked_normal` is task 21's rule. Rejected: task 21's rule inside `normal`, which has no tolerance or face size, so a default would be a hidden modelling choice; and refusing only an exact zero, which returns noise as a direction. This is not the angle test that task 21 rejected: it asks whether a direction has digits, not whether a face is degenerate.
  Revisit: if a real surface is refused that `checked_normal` accepts.
- The unit vectors are crossed, not the partials. Rejected: crossing the partials, which can underflow or overflow for a tiny or huge parameterization.
- The normal at a collapsed side is an error. Rejected: its limit from higher partials, which differs with the direction of approach, and the trait asks for the error.
  Revisit: phase 4, if a loft's point end needs it.
- A partial that overflows fails the whole request. Rejected: returning the finite ones, since the trait says never fewer partials than asked.
- Until the next PR, weights more than 2^100 apart give `Overflow`. Rejected: a wrong number from the fast path.
- The box is the box of the control points. Rejected: sampling, which misses extremes; and Bezier pieces, which need knot insertion.
  Revisit: after knot insertion for surfaces.
- Prior art: the formulas are from Piegl and Tiller, *The NURBS Book*, chapters 3 and 4. No other kernel's code was read.

## PR #122 — 2026-12-13

Task 27, weights of any size for surface partials.
- The partials are taken again in wide numbers when the weights are further apart than 2^100 or an `f64` overflows on the way. Rejected: wide numbers always, which cost time for no gain; and `Overflow` for uneven weights, which PR #99 removed for curves.
  Revisit: the limits are shared with curves, so move them together.
- The retry covers the whole request. Rejected: choosing the arithmetic for each partial, which would mix bits across orders.
- Task 27 is complete. Constant-parameter curves, knot insertion and the record are task 28, so `SurfaceRecord::of` gives `None` for a `NurbsSurface` until then.

## PR #123 — 2026-12-13

Task P4-1, first half.
- The parameter of a circle's spline is the spline's, and `AngleMap` gives the angle. Rejected: keeping the angle, which no rational curve can do; and converting one curve of an edge alone, which leaves its p-curves up to 0.016 rad away (0.8 mm at 50 mm radius).
  Revisit: never for exact splines.
- Equal arcs, at most four. Rejected: quarter turns and a remainder, which makes the arcs unequal, so that the map's first derivative jumps at the last join, and can leave a sliver; and three arcs a turn, or degree 5 for a full turn, against the plan's quarter-turn rule.
  Revisit: if fewer knots are wanted on lofted circles.
- A full turn closes to rounding, not bit for bit. Rejected: copying the first control point to the last, which needs a rule for what a full turn is and makes the end differ from `Circle::evaluate`.
  Revisit: P4-2 or P4-9, if either needs exact closure.
- The corner of an arc comes from its two end directions, and the map is measured from the nearer join. Rejected: the middle angle, which rounds to a coarser grid and moved the radius by 346 EPSILON at 8185 rad (2 now); and the bisector form of the map, which loses all digits beside a join.
- `AngleMap` is a small `Copy` type with both directions as methods, and `joins()` is public. Rejected: two free functions taking a range, which must check on each call that it is at most a turn, and `geometry` keeps that check private.
  Revisit: when G3 adds `from_ellipse`.
- The map is only once differentiable at an interior join. The fit in P4-26a needs a break at each, and S7's bound on the second derivative must be taken arc by arc. No plan change is needed.

## PR #124 — 2026-12-13

Task P4-1, second half.
- The p-curve comes from the 3D curve's rounded control points. Rejected: the circle's centre and radius in the plane's axes, a second rounding path that each new shape would repeat; and from `Circle2`, which adds another shape to match.
  Revisit: if a p-curve is needed more exact than the 3D coordinates hold.
- The plane is given by its `Frame`. Rejected: `&Plane`, whose domain must already hold the p-curve, when a planar profile (P4-9) sizes its plane from its p-curves.
  Revisit: if callers pass the wrong frame in practice.
- A control point off the plane by `linear` or more is an error (`<` accepts). Rejected: projecting with no check, which returns a p-curve that breaks `Curve2`'s contract in silence; and measuring the curve itself, a closed form per shape, to accept a band up to `sqrt(2)` times as wide. P4-9 wants a tenth of the tolerance and passes a tighter `Tolerance`.
  Revisit: if an imported tilt is refused wrongly.
- Every constructor that takes a plane returns the curve and its p-curve together; there is no public p-curve helper. Rejected: converting one alone, which leaves the edge's pair 0.016 rad apart. The helper stays `pub(crate)` until P4-9 needs it.
- `nurbs` depends on `numeric` directly, so these constructors take a `Tolerance`. Rejected: a bare `f64` distance, where every neighbouring constructor takes a `Tolerance`.

## PR #126 — 2026-12-13

Task 28, first PR: records of curves and p-curves.
- A spline record holds what the constructor takes: the knots as degree and a flat list, the points, and the weights. Rebuilding goes through `KnotVector::new` and the constructor. Rejected: `from_unclamped`, which would accept a vector that the shape refuses and change its knots; and a normalised form, which breaks the bit-for-bit promise.
- Splines come back bit for bit, signed zeros included. Rejected: a tolerance, which a spline has no use for and which would make `build` of a tiny curve fail as `Line` does.
- Weights are always written, even when all are 1. Rejected: leaving them out when equal to 1, which makes two spellings of one record and a default that must never change.
- The three builders return one `RecordError` that wraps `GeometryError` or `NurbsError`. Rejected: a `GeometryError` variant for spline faults, since `geometry` is below `nurbs` and cannot hold its error; and the error as text.
  Revisit: when a third crate has shapes to record; it is one more variant.
- `LoadError::Geometry` holds the `RecordError`. Rejected: a second variant for splines, which would make `topology` depend on `nurbs` only to name an error.
- The records own their lists, so they lose `Copy`. Rejected: an `Arc` of the shape in the record, which is cheaper to make but is not plain data. The cost is that `of` copies the lists, also where `validate()` and `step` only want the type.
  Revisit: if that copy shows in a profile; add a function that only names the type.
- Knots are a small record of their own, with the flat list the constructor takes. Rejected: distinct knots with multiplicities, which need a conversion each way.
- `records` depends on `nurbs`, and `nurbs` gets no `serde` feature. Rejected: serde on the `nurbs` types, since the saved form is the record and the types would then have two.
- Export refuses a spline by its name, with no catch-all arm in `shapes.rs`. Rejected: `NoRecord`, whose text would be false, since the spline has a record; and a catch-all arm, which would hide the next shape from the compiler.
  Revisit: when S4 writes splines.
- `validate()` still skips the winding of a loop with a `NurbsCurve2`, even a straight one. Rejected: judging splines here, which is task S8b.

## PR #127 — 2026-12-13

Test gaps from the stress test of 88de55b.
- An arc with the wrong `same_sense` stays accepted on import, and is recorded in enhancements.md. Rejected: a check in import alone, which would repeat part of S3b and not cover planes.
  Revisit: when S3 or S8 is done; import can then run them.
- The fault that takes the lowest ID for `last_id` gets no test, since loading moves past every ID in the record anyway. Rejected: asserting the field, which pins a value nothing reads.

## PR #128 — 2026-12-13

Task 28, second PR: knots and constant-parameter curves of surfaces.
- Curves and surfaces insert knots through one function, which refines any number of control polygons on the same knots. Rejected: a second copy of the step for surfaces, which could drift from the curve's rules for clamping and weights.
- Weights are scaled by 2^52 over the whole net or not at all. Rejected: scaling each line of the net on its own, as for a lone curve, which changes the surface, since the lines are blended with each other's weights.
  Revisit: with PR #106's rule, if a limit on the weight ratio is set.
- A curve at a constant parameter is found by inserting the parameter until it has full multiplicity, and taking the control points there. Rejected: de Boor's algorithm on each line, returning its weight too. It touches only the rows that act, but is a second place for the clamping and scaling rules, which keep a flat patch flat and equal weights equal.
  Revisit: if these curves are made in a hot loop; cut each line to the rows that act first.
- At an end of the domain the curve is the side of the net, with nothing computed. Rejected: the same path as inside, since a knot cannot be inserted at an end.
- A collapsed side gives a curve that stays at one point. Rejected: an error, since the surface is valid there.
- Two methods for each operation, `_u` and `_v`. The curve methods are named for the parameter held constant. Rejected: one method with a direction argument, which needs a new public enum and reads worse where the direction is fixed.
  Revisit: if callers loop over both directions.

## PR #129 — 2026-12-13

Task 28, third PR: the surface record. Task 28 is complete.
- The record holds the net as one flat list in the order `NurbsSurface::new` takes, `v` fastest. Rejected: a list of rows, which is easier to read in JSON but can be ragged and is a second shape for the same data. This settles PR #119's "before surfaces are saved": the order is now in files.
- The knots of each direction are a `KnotVectorRecord`, as for curves. Rejected: loose degree and knot fields, four of them on a surface.
- `u` knots are built before `v`, then the surface's own checks run. Rejected: checking both directions together, which would give an error the constructors never give.
- `SurfaceRecord` loses `Copy`, since it owns its lists. Rejected: an `Arc` of the surface in the record, which is not plain data.
  Revisit: if copying the lists shows in a profile.
- Export refuses the surface by name, with no catch-all arm, so the next shape is a compile error there. Rejected: `NoRecord`, which would be untrue.
  Revisit: S4, which also decides whether faces on one spline surface can enclose a volume.

## PR #130 — 2026-12-13

Task 32, first part: approximation to a tolerance.
- A new knot goes in the span of the worst residual: at the point, or at the data parameter nearest the middle of the span if the point is in the outer quarter (`>=` a quarter from both ends keeps it). This is not "at the worst residual" as plan.md words it; the owner approved it on 2026-12-13. Rejected: always at the worst point, which on one sine period (401 samples, cubic, free ends, 1e-2) stops at 41 knots with a residual of 0.13, because the worst point of a smooth fit is an end and knots pile up there; always in the middle, which needs 83 knots where 35 do for ten teeth; a knot in every span over the tolerance, which uses more knots than needed. This rule meets that case with 4. The quarter is a choice: an eighth gave similar counts on most shapes.
  Revisit: if a case turns up that the quarter handles badly.
- `Stalled` means no data parameter is left in the spans of the points over the tolerance. Rejected: a stop after a few knots that do not bring the residual down by a fixed share, which refused ten periods of a sine and the single period above, since with equal features the largest residual hardly moves until each has knots; and a stop as soon as the single worst point has no place, which gave up on eight bumps that reach 1e-4.
- A rank-deficient system after a knot was added is a stop reason, beside the plan's budget, tolerance and Schoenberg-Whitney. Rejected: returning the solver's error, which names a column the caller never saw. A failure of the first fit is the caller's data and is returned as it is, not wrapped.
- Success is a residual `<=` the tolerance. The residual is the curve's distance at the data parameters, and success does not look at the curve between them. Rejected: also requiring the bound between points to be within the tolerance, since a coarse sampling of a curved edge would then never meet any tolerance. The bound is a separate function.
  Revisit: if S7 needs the two together.
- The stop is one error, `ToleranceNotMet { reason: StopReason, .. }`. Rejected: one variant per reason, which repeats the residual and the counts in each; and reusing `SchoenbergWhitney`, which loses what was reached.
- End conditions that fix more control points than a curve with no interior knot has (a cubic with two derivatives at both ends) start the fit with the knots they need, spread over the data parameters. Rejected: refusing them, which rules out a cubic that is G2 at both ends.
- The loop is written over a slice of curves already, with one in this PR. Rejected: a rewrite in PR C. Per-curve faults carry no curve index, to keep `FitError` `Copy` and small; only `DomainMismatch` names one.
  Revisit: if callers need to know which set is wrong; a wrapper type with the index is the alternative.

## PR #131 — 2026-12-13

Task 32, second part: the bound between points.
- The claim is two numbers: `max_residual`, exact at the data points, and a separate bound between them. The bound is against the chords of the data, since there is no source curve to measure against. Rejected: making the tolerance hold on the bound too, since a coarse sampling of a curved edge would then never meet any tolerance, whatever the fit.
  Revisit: if design.md's "convex-hull bound between them" is meant to be part of success; it is one line in the loop.
- The bound is the largest distance from a chord to the control points of the curve's Bezier pieces, found from blossoms by the de Boor triangle (Ramshaw, "Blossoms are polar forms", 1989; The NURBS Book, ch. 5), with weights as a weighted mean at each step. Rejected: the B-spline control polygon of the span, which is looser and mixes in data far from the interval; inserting knots in a copy of the curve until each piece is Bezier (`insert_knot`), which copies the curve for every insertion and can fail on weights far apart; and dense sampling, which is not a bound.
- Points at one parameter are replaced by their mean. Rejected: a chord for each of them, which has no meaning where the curve takes one value.
- The generic core is private and the two public functions are one for each point type. Rejected: a public function on rows, since no caller has rows for it and it needs the weights.

Edit (2026-12-13): the weights of a piece carry an exponent of their own, so any weights a curve can have give a right bound. Rejected: scaling them by one power of two, since they can be further apart than an `f64` holds; an error for such weights; and making the wide numbers of `nurbs` public.

## PR #132 — 2026-12-13

Task 32, last part: shared knots.
- Sets keep their own parameters, point counts and ends, and share the knot vector; only the first and last parameters must agree, exactly. Rejected: one parameter list for all sets, since a loft's sections are not sampled at equal parameters; and the caller choosing the knots, which is what task 32 is for.
  Revisit: if lofts need the sets' domains to differ by rounding.
- The worst row is sought over all sets (ties: lowest set, then lowest row), and the budget counts a shared knot once. Knots may go to a parameter of any set. Rejected: fitting each set alone and merging the knot vectors, which gives more knots than the worst set needs and no single budget.
- A set that cannot determine a control point for a shared knot stops the whole fit with `SchoenbergWhitney`. Rejected: dropping the knot for that set, which breaks one knot vector for all.
- The starting knots are enough for the set whose end conditions need the most. Rejected: the first set's need, which fails for a later set.
- Faults inside one set carry no set index, except `DomainMismatch`. Rejected: a wrapper error with the index, which makes `FitError` larger and no longer `Copy`.
  Revisit: if loft callers cannot find the faulty set; fitting each set alone finds it.

## PR #133 — 2026-12-13

Task 29, first PR: normal curvatures at a point.
- The result is three numbers about a direction: along, twist and across. Rejected: mean and Gaussian curvature, which can agree when two surfaces do not; and principal curvatures, whose directions are undefined on a sphere.
- The formulas use unit partials. Rejected: the textbook `E, F, G` and `L, M, N`, which square lengths and overflow or underflow for partials an `f64` holds.
- `new` refuses only what it cannot compute. The caller applies the undefined-normal rule first. Rejected: a tolerance argument, which would be a second place for that rule.
- A second partial is dotted with the normal before it is divided by the lengths, so one near the smallest `f64` loses digits (partials of about 1e-140). Rejected: dividing first, which can overflow in the part that the dot product removes.
  Revisit: not expected at model sizes.

## PR #134 — 2026-12-13

Task 29, second PR: the mismatch along a boundary.
- It is in `geometry`, over the traits. Rejected: `nurbs`, which would leave out planes and cylinders; and test support, since callers want the number too.
  Revisit: a crate of their own if such measures multiply.
- The two paths share a parameter, as p-curves do. Rejected: matching by nearest point, which needs phase 5's search and hides paths that disagree; and naming a side of each surface, which leaves out trimmed boundaries.
  Revisit: when phase 5 has nearest points, for edges with loose p-curves.
- A gap is an error, strictly under the tolerance as for coincidence. Rejected: measuring anyway, which turns paths that run opposite ways into a believable number.
- The sign comes from the side each surface is used on. Rejected: turning a normal when the dot product is negative, which calls a cusp smooth.
- The difference is the largest over all directions. Rejected: only across the boundary, which is the same number where the surfaces are G1, but misses twist where they are not.
- Samples with no normal are skipped and counted, and `None` means nothing was compared. Rejected: an error, since a loft that closes to a point is a target case; and 0, which reads as a match.
- The boundary is cut at path breaks and at crossings of surface breaks. Rejected: even samples over the whole range, which miss a narrow span and one-sided values at a knot.
  Revisit: if a proven bound is needed, from Bezier pieces, for splines only.
- Along a break, the side comes from the path's speed at the piece's midpoint, or from the step between the piece's ends where that is larger. Rejected: the speed alone, which is zero at the midpoint of `t^3` and then picks the side above whatever was asked; and the step alone, which is zero on a closed path.
- The result is in 1/mm. Rejected: relative to the curvature, which has no meaning beside a plane.

## PR #135 — 2026-12-13

Task 29, third PR: tests on NURBS surfaces. Task 29 is complete.
- They are in `nurbs`, which can see both crates. Rejected: in `geometry`, which would need a dev-dependency on a crate above it.

## PR #137 — 2026-12-13

Task 33, first part: parameters for a grid.
- A step between two lines of a grid counts as its length to the exponent, summed over all lines, and the sums are divided by the total. Rejected: the mean of each line's own parameters, as in The NURBS Book, ch. 9 (cited from memory), which gives a short line the weight of a long one, so that a pole spread by rounding adds noise or fails; the first line's parameters for all, which is wrong where lines differ; and leaving out lines that are exactly one point, which does nothing for those that nearly are.
- A step that moves no point in any line is an error at every exponent. Rejected: accepting it at exponent 0, where its parameter would differ, since the grid then has one line twice.
- A fault in the parameters of a grid is one error, `GridParameters { direction, fault }`. Rejected: the curve's variants, which do not name a direction; each of them twice; and a boxed error inside, since `FitError` is `Copy`.

## PR #138 — 2026-12-13

Task 33, second part: the least-squares surface on given knots.
- The fit is every line along `v`, then every column of the result along `u`, which is the exact minimiser of the whole problem, since its matrix is a Kronecker product. Rejected: one system over all control points, which needs a new solver for the same answer.
- All boundaries are free. Rejected: fixed corners or boundary curves, since the minimiser with them does not split into two directions, and plan.md asks for none.
  Revisit: if phase 4 needs a fitted surface to meet its neighbours at an edge.
- No separate function to interpolate a grid. Rejected: one that chooses the knots too. This function with as many parameters as control points interpolates.

## PR #139 — 2026-12-13

Task 33, third part: a surface to a tolerance.
- Each step fits with one more knot in `u` and one more in `v`, and keeps the fit with the smaller sum of squared residuals, `u` if equal. Rejected: the smaller largest residual, which does not fall until each of several equal features has its knots, so useless knots go to the other direction (four periods of a sine: 325 control points, not 100); the direction of the worst point, which is arbitrary where points tie along a line; taking turns, which adds a useless knot for each useful one on a ridge; and a knot in both at once.
  Revisit: if the two fits for each knot are too slow.
- No progress is required of a knot, as for curves (PR #130), so a direction may use up its places on knots that do not help. Rejected: a stop when the residual does not fall, for the reason given there.
- A stop reports the last fit, whose largest residual can be higher than an earlier one's. Rejected: keeping the best fit so far, which curves do not do either.
  Revisit: both together, if a caller uses what a stop reached.
- Each direction has its own knot budget, and the budget is the reason for a stop only when both are used up. Rejected: one total, which a ridge could spend in the wrong direction.
- A stop is one error, `SurfaceToleranceNotMet`, with task 32's `StopReason` and a direction where the reason is about one knot. Rejected: `ToleranceNotMet`, which has one knot count and no direction.
- The tolerance is checked at the grid points only, with no bound between them. Rejected: a surface version of `curve_sag_bound`, which plan.md does not list.
  Revisit: if design.md's bound between points is meant for surfaces too.

## PR #140 — 2026-12-13

Task 33, last part: the hard-input corpus for fitting. Task 33 is complete.
- Cases record the current answer, wrong ones included, beside the right one worked from how the input was built. Rejected: recording only cases the fits get right, which hides the limits; and `#[should_panic]` or ignored tests for the wrong ones, which would not notice a change.
- A recorded number is rewritten with a reason in this file, never loosened. Numbers from sampling or a cancellation have a tolerance stated beside them. Rejected: one wide tolerance for all.
- The corpus follows the algorithms, where design.md asks for it first, since tasks 31 and 32 were done. Rejected: moving it to phase 4, where lofts need these cases.
  Revisit: lofts and booleans, whose corpora come before the code.

## PR #141 — 2026-12-13

A free halfedge among those an Euler operator moves.
- It is refused before anything changes, by the function that collects the halfedges. Rejected: undoing the change after the error, which needs the inverse of each half-done step; and leaving it to B3, since the operators promise today that a failure changes nothing.

## PR #145 — 2026-12-13

P4-2, reversal.
- A reversed knot is `fl(fl(a + b) - k)`, with the end knots copied. Rejected: `a + (b - k)`, which is not exact on a domain `[-c, c]` and is not what a caller gets from `a + b - t`; and computing the ends, which can move the domain by an ulp.
- Knots whose order rounding loses are an error, `KnotsCollide`, naming the input pair. Rejected: nudging them apart, which moves a parameter silently; and merging them, which raises a multiplicity and changes the curve. Rejected too: naming the images, which a caller cannot tie to its curve.

## PR #146 — 2026-12-13

P4-2, join.
- The result keeps the first curve's parameter and moves the second's; knots are copied where the ends already line up. Rejected: requiring them to line up, which pushes the shift onto every caller; and rescaling the second curve, which changes its speed.
- The join point is the first curve's, bit for bit. Rejected: the midpoint of a gap under tolerance, which moves both curves.
- Equal degrees only. Rejected: raising the lower degree here, which is P4-4's work.
- P-curves join only where their points are equal. Rejected: a gap argument in parameter units (see PR #11). Two edges that meet within tolerance in 3D need their p-curves made again.
- The second curve's weights are scaled in wide numbers, and all are scaled by 2^52 if one would be subnormal. Rejected: an `f64` factor, which refuses curves whose weights are 1e-300 and 1e300 throughout.

## PR #147 — 2026-12-13

P4-2, moving the start.
- The domain is kept. Rejected: `[start, start + (b - a)]`, which can pass `MAX_KNOT` and would not share a parameter with an unmoved p-curve.
- Closed means the end points are within the linear tolerance. Rejected: exact equality, which refuses imported closed curves whose ends differ by rounding.
- A zero tangent at an end is `UndefinedTangent`, not a crease. Rejected: calling it a crease, a cause that is not true.
- A start at an end of the domain returns a copy. Rejected: an error, which would fail a loop over a ring's vertices at the one that is already the start.
- The old start stays a knot of multiplicity `degree`. Rejected: removing it where the curve is smooth, which needs P4-3 and its own tolerance.
- End tangents are differences of control points. Rejected: derivatives, which can overflow or round where the direction is fine.

## PR #148 — 2026-12-13

How the bound of a knot removal is computed, and how weighted error becomes a distance (P4-3).
- Chosen: put the removed copies back into the new curve with `insert` and compare control points and weights with the input's, taking the longest of `(P_j - Q_j) + (1 - v_j / w_j)(Q_j - Q_k)` for `j`, `k` within the degree, plus an allowance for rounding. It bounds the whole change, and for weights each point's error is taken relative to its own weight, so it is a distance and does not depend on where the curve is. Rejected: the book's test at the middle of the two sweeps, summed over the copies (4 where the change is bounded by 2.5 in the by-hand case); the largest error of weighted points over the smallest weight, `(dA + R dw) / w_min` (grows with the distance from the origin: 6 where this gives 2/3 and the curve moves 0.27); the book's tolerance on 4D points scaled by the smallest weight and the largest point (recalled, not opened; gives no distance back).
- Chosen: the most copies that stay within the limit, and a copy that cannot be made, or has no finite bound, is a count, not an error. Rejected: stopping at the first copy over the limit (two copies can be nearer than one); an error, which would lose the copies already out.
- Chosen: leave out the equation with the largest `l`, so the miss is smallest and no error grows. Rejected: always the middle one, four times worse in the by-hand case and loses digits on uneven knots.
- Chosen: the bound always includes a rounding allowance, so a limit of 0 removes nothing; a negative or NaN limit is `InvalidTolerance`, as in `fit`. Rejected: the bare formula, which the true change exceeds by an ulp; silently removing nothing.
- The derivation of the bound is ours, from Boehm's insertion rule (The NURBS Book, ch. 5; Tiller 1992, neither opened). The new point is added to the local origin in wide arithmetic before it becomes an `f64`; converting the shift first refused finite points more than `f64::MAX` from the origin.

## PR #149 — 2026-12-13

G3, part 1: the box code of `Circle`.
- It is shared with the ellipses as one function. Rejected: a copy per shape, and building `Circle` on `Ellipse`, which would change `Circle`'s results in the last bit.
- A checker found that the claim "a misplaced extreme changes the box by far less than rounding" does not hold for an arc that starts many turns out: the box can be too big by about `radius * ulp(start)`, never too small, as `Circle` was before. Logged in enhancements.md, not fixed.
  Revisit: if a caller needs a tight box for such arcs; clamp with `u.max(start)` before evaluating.

## PR #150 — 2026-12-13

G3, part 2: `Ellipse`.
- Radii are named `x_radius` and `y_radius`, after the frame axes. Rejected: major and minor, which forbids the second being longer, or swaps the axes and moves the parameter. Revisit: no, since records hold the names.
- Equal radii stay an `Ellipse`. Rejected: turning into a `Circle`, since a caller would get another type depending on the last bit of a radius. Revisit: if a body pairs the two on one edge.
- An arc's length is measured by an inscribed polygon of 32 chords when the cheap bound cannot decide. Rejected: smaller radius times angle, which refuses real edges on long thin ellipses; larger radius times angle, which accepts arcs shorter than the tolerance; the chord, which is wrong for a hairpin; an elliptic integral solver, for a decision that 0.1% settles; and 24 chords, which wrongly refuse an arc 1.1e-3 over the tolerance on a very thin ellipse. Revisit: if the kernel gets a general arc length.
- An ellipse in an export is refused with `ExportError::Unsupported`, which task 28 added for splines. Rejected: `NoRecord`, whose message would be false; and no check until G9, which would not compile. Revisit: G9 stops using it for ellipses.

## PR #151 — 2026-12-13

G3, part 3: `Ellipse2` and its winding.
- `Ellipse2` keeps the edge's angle as its parameter. Rejected: a rational spline, whose parameter is not the angle, so it cannot be paired with an exact `Ellipse`. Revisit: no.
- It is two vectors, `start` and `quarter`. Rejected: perpendicular axes, two radii and a winding, since an affine image of a circle would need a decomposition that rounds and shifts the parameter by a constant angle. Revisit: if something needs the axes; an accessor can work them out.
- `Ellipse2::new` takes a tolerance, so `Curve2Record::build` does. Only the angular part is used, on the angle between the vectors, not its sine; it guards the shape itself, not a distance in `(u, v)`. Rejected: refusing only exactly parallel vectors, which accepts a p-curve with no reliable inside; a fixed constant in `records`, which breaks the rule that a tolerance is passed in; and storing the tolerance in the record. Revisit: if a real surface is stretched so far that a valid ellipse falls under it.
- `validate()` works out the turn of a one-edge ellipse from the record, by `orient2d`. Rejected: a `winding()` method as `Circle2` has, because nothing else would call it; and the sign of an `f64` product, which underflows. Revisit: S8a, which replaces this arm.
- `Ellipse2::derivatives` is not checked for overflow beyond the position, as for the other shapes. Rejected: returning `Overflow` for any infinite derivative, which widens the trait's promise for every shape. Logged in enhancements.md.

## PR #152 — 2026-12-13

- One extrusion function per profile type, chosen by type. Rejected: one function over `&dyn Curve` with downcasting, which hides the rule, and recognising lines or circles in spline input (the plan's rejection).
- A line gives a `Plane` even for an oblique push: the plane's `u` domain is widened to hold the parallelogram and the returned `ParameterMap` carries the shear. Rejected: a plane only for a perpendicular push (a slanted box's sides should be planes), and a skewed plane (`Plane` has orthonormal axes).
- The `ParameterMap` (`shear`, `scale`) is returned in place of a promise that `v` is the distance. Rejected: making `v` the distance, impossible for a plane with unit axes. This deviates from plan.md's "`v` the distance" for the plane.
- The plane's normal is made square to the line before `Frame::new`. Rejected: the cross product alone, which for a push nearly along the line leans towards the line and turned `x` off it (4.8 mm off at 1e-10 rad on a 1e4 mm line).
- `length` is positive and the direction is signed; a length exactly at the linear tolerance is accepted, as `Plane::new` does. Rejected: a signed length, which would hide the direction, and a range (P4-L14).
- `ConstructError` wraps `GeometryError` and `NurbsError`. Rejected: reusing `GeometryError`, which cannot carry a spline's error.
- `construct` depends on `numeric`, `geometry` and `nurbs`, not `fit`. Rejected: listing `fit` now, as plan.md and design.md do; nothing in P4-7 uses it, so it is added by the first task that does (P4-12).

## PR #153 — 2026-12-13

- A circle pushed within the angular tolerance of its axis, either way, is a `Cylinder`, and the sideways error is returned as `deviation`. Rejected: snapping the direction silently, and exact parallel only (the plan sets the rule on the angular tolerance). `<`: just under is a cylinder, at it a spline.
- A cylinder pushed against its axis has a negative `v` range and keeps the circle's frame. Rejected: flipping the frame, which reverses the angle and changes the domain, so the profile edge would no longer be at the circle's own parameter.
- A spline is refused when its control points seen along the direction lie within the linear tolerance of one line, unless the curve is itself straight; a straight spline pushed across the direction is a strip. Rejected: planarity alone, which refuses straight strips, and finding the curve's plane, which is P4-9's job.
- A circle that becomes a spline is judged by its angle to the circle's plane and by the same flat test. Rejected: the angle only, which accepts a sheet 1e-9 high that the circle's own spline would be refused for.
- A circle in the profile's plane is judged by angle only. Rejected: also testing the height against the linear tolerance (open question for the owner).
- A spline surface for a circle uses the spline's parameter in `u`, not the angle, and its map is `shear` 0, `scale` 1. Rejected: converting to the angle, which no rational surface can follow (see `nurbs::AngleMap`).
- A spline surface is refused for a length over `MAX_KNOT` (2^20 mm) through `KnotVector::new`, and a cylinder or plane is not. Rejected: a separate length limit in `construct`.

## PR #154 — 2026-12-13

P4-5, curves.
- `>=` is a crease, `<` smooth. Rejected: `Tolerance::is_parallel`, which calls a full reversal parallel.
- The angle is `atan2(|a x b|, a . b)` on unit vectors. Rejected: `acos` of the dot product, which gives 0 for 1e-11 and pi for pi - 1e-11.
- Only listed breaks are tested; a cusp inside one polynomial piece is not found, and a knot put at the cusp makes it a break. Rejected: sampling inside spans, which has no stopping rule.
- The crease angle is a plain `f64` in `(0, pi]`. Rejected: reading it from `Tolerance` alone, which cannot carry "a larger angle"; accepting values above pi, which would silently find nothing.
- Detection is on `dyn Curve`, cutting on `NurbsCurve`. Rejected: detection on `NurbsCurve` only, which edges stored as other curves could not use.
- A new `CreaseError`. Rejected: new `NurbsError` variants, since a crease angle is not a construction error.
- The join of a closed curve is not examined. Rejected: treating the start as a break, which it is not by the curve's `breaks()`; `with_start` decides it.
- Cutting returns `Vec<NurbsCurve>`. Rejected: one curve with full-multiplicity knots, since edges and faces need separate curves.
- Limit: rounding in stored control points can look like a crease at `1e-11` (a 0.1 mm circle 100 m from the origin has join angles near 1e-10). Rejected: an allowance for rounding in the rule; the caller passes a larger angle.

## PR #158 — 2026-12-13

P4-5 part 2, finding surface creases.
- A surface crease is the angle between one-sided unit normals, the largest over fixed samples. Rejected: the angle between one-sided `S_u`, which flags a pure shear of the parameters. Rejected: sampling only at knots or net corners, which misses a fold that dies out along the line. Rejected: adaptive refinement, whose answer depends on a stopping rule.
- Limit: a crease between samples is not seen; `CREASE_SAMPLES_PER_SPAN` (8) is public so the limit can be stated.
- An undefined normal skips its sample and is counted in `skipped`. Rejected: an error, since spline spheres and cones have poles on their break lines.
- The undefined rule is the shared `normal_is_undefined` with a caller-supplied `NormalScale`. Rejected: a private `16 EPS` rule on unit partials, which would disagree with task 29 and P4-6 near a pole.

Edit (2026-12-13): the rejected `S_u` angle is what design.md's "one-sided tangents" means for a surface; the owner kept one-sided normals. Detection is on `dyn Surface`, as for curves (PR #154). Rejected: `NurbsSurface` only, which surfaces stored as other types could not use. The limit of fixed samples is in enhancements.md.
Revisit: if a real crease is missed between samples; raising `CREASE_SAMPLES_PER_SPAN` is cheap and keeps the API, adaptive refinement changes results.

## PR #159 — 2026-12-13

P4-5 part 3, cutting surfaces at creases.
- A partial crease cuts its whole line. Rejected: cutting a part of a line, which leaves pieces that are not rectangles in the parameters.
- Surface cuts return `out[i][j]`, strips in `u` each cut in `v`. Rejected: a flat list, which loses the neighbours' indices.
- `split_at_u` and `split_at_v` insert the knot to full multiplicity and cut the net. Rejected: restricting twice, which would not share a row bit for bit.

Edit (2026-12-13): `split_at_u` and `split_at_v` use task 28's `insert_knot_u` and `insert_knot_v`; with the owner's OK, P4-5's dependency line in plan.md now names 28.
Revisit: a partial crease cutting its whole line, when trimmed or non-rectangular faces exist; `split_at_creases` in `crates/nurbs/src/crease.rs` would cut only the covered range, which changes its return type and its callers. The `out[i][j]` grid is cheap to reverse: a flat list is a wrapper over it.

## PR #160 — 2026-12-13

SS-1, a crease sample that rounds to the end of its span.
- An inner sample that rounds to the end of a span a few ulps long is read from inside the span (`Side::Before`), as the last sample is. Rejected: skipping the sample, which would lose the crease on a span that short; and reading it `Side::After`, which reads the next span and so compares the wrong two normals.
  Revisit: if a span's samples need a rule for ulp-wide spans beyond this; change the `inside` choice in `find_surface_creases` in crates/nurbs/src/crease.rs. Cheap to reverse: one condition and its test.

## PR #161 — 2026-12-13

A reversed curve that refuses to reverse again (stress, ~3 in 10,000) is documented and pinned by a test, not fixed. Rejected for now: mirroring from the nearer end, which changes the formula recorded for P4-2 and can move other knots by an ulp, too late before a freeze.
Revisit: when a loft or sweep needs to reverse a section back; change `image` in crates/nurbs/src/reverse.rs and the test that pins the refusal. Cheap to reverse: one function and one test.

## PR #162 — 2026-12-13

P4-4: degree elevation.
- Chosen: the plan's route: Bezier pieces, raise each by blending, then `remove` the added copies (Piegl and Tiller, The NURBS Book, ch. 5.5 and 5.4). Rejected: a direct formula on the whole curve (the plan's reason: harder to review, gains only speed). Not taken for now: averaging polar forms by knot insertion (Prautzsch 1984; Ramshaw 1989; both recalled, not opened). It measured within 2.4e-15 at every degree to 24, where this route loses digits from degree 8 up. Logged in enhancements.md. Revisit: if P4-10 needs degrees above about 8, or many interior knots; add the route in a new module in `crates/nurbs/src`, share the blend of `insert.rs`, change `elevate_degree` to call it. Costs about 130 lines and an edit of the plan's P4-4 entry (the owner's).
- Chosen: one degree per call, the bound returned. Rejected: a `times` argument (hides how the loss adds up) and a `max_error` argument (every caller would pass infinity or a guess). Cheap to reverse: add a wrapper.
- Chosen: removal with limit infinity and an exact count `p - m` per knot; a shortfall is `ElevationFailed`. Rejected: accepting fewer copies out, which would return a curve with extra knots.
- Chosen: the bound is the removals' bounds plus an allowance `32 (p + 1) max(EPS size, 5e-324)`. Rejected: the removals' bounds alone, which is 0 for a polyline raised and was below the true change in 3 of 24 measured rows.
- Chosen: a new error `ElevationFailed { knot, removed, needed }`. Rejected: `Overflow` (a refused weight is not a non-finite result) and `WeightsTooFarApart` (documented for subnormal weights alone). Breaking for exhaustive matches. Reached at a high degree with several knots and uneven weights; one such curve is a test.
- Chosen: the whole route inside `with_normal_weights`, the bound passed out through a `Cell`. Rejected: changing it to `FnMut`, which touches `insert.rs` more.
- Chosen: a blended weight strictly below `f64::MIN_POSITIVE` (`<`) is refused and triggers the 2^52 scaling; exactly `MIN_POSITIVE` is kept, as knot insertion does. Rejected: `<=`, which would scale curves whose weights are all normal. Cheap to reverse.


## PR #164 — 2026-12-13

Task P6-1, first half.
- One generic `Report<R>` with the role as a parameter. Rejected: a type for each operation, which the feature tree would have to know one by one; and a string or trait object for the role, which loses exhaustive matching.
- The key of an entry is the result entity, and `Kept` and `Moved` carry nothing. Rejected: carrying the operand's ID, which lets a mismatch be written down.
- Removed entities are listed, not inferred. Rejected: taking every unmentioned operand entity as removed, which makes a forgotten one look right.
- An operand entity named by a piece and a merge, or by two merges, is in pieces. Rejected: an error, which leaves overlapping faces (P5-38) with no valid report; and two fates, which design.md rules out.
- Sources and request indices are sets. Rejected: lists, whose order means nothing, which can hold duplicates, and which make two equal reports unequal. What order would tell goes in the role.
- A `Made` entry may have no sources. Rejected: requiring one, since a cap is named by its role alone.
- The checker takes `Inventory` lists, not bodies. Rejected: bodies, because an operation consumes its operands and the caller no longer has them.
- The checker returns the first fault in a fixed order. In a merge, each source is checked before the count. Rejected: collecting all faults, which tests and callers do not need; and counting first, which hides a bad source behind a short merge.
  Revisit: if a feature tree wants to show every fault of a report at once.
- IDs in the result are taken to be unique across kinds, as they are in a body. Rejected: another error for it, which only an inventory made by hand can reach. Operands are checked, because two bodies can share IDs.
  Revisit: if anything but a `Body` becomes the source of an inventory.
- `Inventory::of` skips an entity whose ID lookup fails. That cannot happen for a live entity of a body, and a test with removed entities and reused slots shows the inventory follows the live ones. Rejected: returning a `Result`, for a fault the public API cannot produce.
  Revisit: if `Entities` can ever hold a live entity without an ID; `Inventory::of` in `crates/kernel/src/check.rs` would return a `Result` (cheap now, a breaking change once callers exist).

## PR #166 — 2026-12-13

Task G5, part 1, `Cone::new`. The cone records constructor inputs, so a record rebuilds it with the same checks.
- `v` is the distance along the axis, as the plan says. Rejected: the distance along the surface, which makes a circle's height `v cos a`.
- Three half-angle errors: `InvalidHalfAngle`, `ConeIsCylinder`, `ConeIsPlane`. Rejected: one `DegenerateCone`, which hides what to build; returning a `Cylinder`.
- A domain may start past the apex by at most the linear tolerance, measured along the surface. Rejected: refusing any negative start radius, which refuses an apex found by `-R / tan`; comparing the radius, which at a half-angle of 1e-6 rad lets a face run 10 mm past the apex.
- The shortest domain is measured along the surface (`height / cos a`). Rejected: the height, which refuses a ring 2 mm wide at 1e-6 rad from a plane.
- The radius at `v = 0` may be zero. Rejected: `Cylinder`'s "radius above the tolerance", which would force a cone from its apex to start just above 0.
- A domain whose largest radius is `<= linear` is `ExtentBelowTolerance`, since the normal is undefined on all of it. Rejected: accepting a face with no normal anywhere.
- One side of the apex, widening with `v`, and no negative half-angle; reverse the frame to narrow upwards. Rejected: a signed half-angle, two spellings of one surface.
- Each shape names its own domain error (`PastApex` here; G6 and G7 add theirs). Rejected: one shared variant whose number would be a radius, a latitude or a distance depending on the shape.
  Revisit: if G6 and G7 find a shared domain error reads better; replace `PastApex` in crates/geometry/src/error.rs, a breaking change to `GeometryError`.

## PR #167 — 2026-12-13

Task G5, part 2, `Surface for Cone`.
- The cone stores the linear tolerance, and `normal` returns `UndefinedNormal` when `r(v) <= linear`. Rejected: the exact apex (`cos(pi/2)` is not 0 in `f64`, nor is `R + v tan` at `-R / tan`); inventing a direction at the apex; a tolerance argument on `Surface::normal`, a trait change for every implementor; `normal_is_undefined` with a `NormalScale`, which needs a face size `normal` lacks. G6's sphere follows with `R cos v <= linear`.
  Revisit: if a face size becomes available to `normal`; replace the stored tolerance in `Cone` (crates/geometry/src/cone.rs) and change the trait for every shape, which is expensive.
- The bounding box finds its extremes itself, one rim at a time. Rejected: G3's `arc_bounding_box` (crates/geometry/src/circle.rs), which takes one positive radius and cannot hold a rim of radius zero at the apex or slightly negative past it; a `Circle` per rim, for the same reason.
  Revisit: when G6 and G7 need the same for the sphere and torus; let `arc_bounding_box` take a signed radius and call it once per rim from `Cone::bounding_box`. Cheap to reverse; one method. Listed in docs/enhancements.md.

## PR #168 — 2026-12-13

Task G5, part 3, records and STEP.
- A record holds constructor inputs, not the tolerance, as for every shape. Rejected: storing the tolerance in `SurfaceRecord::Cone` alone.
- STEP export refuses a cone with the existing `ExportError::Unsupported`. Rejected: a `Cone` variant of the error, which G6 and G7 would copy.
  Revisit: when G9 writes cones to STEP; remove the refusal in crates/step/src/shapes.rs and its test. Cheap to reverse.

## PR #171 — 2026-12-13

Task P6-1, second half.
- `join` checks both reports before it joins them. Rejected: joining unchecked, which can turn two wrong reports into one that passes, and lets a forgotten entity pass as removed.
- `join` refuses to merge an entity that the first step made. Rejected: picking a role for the merged entity, which is a guess. The operation says `Made` with a role instead.
- A part of a merged entity, or a merge of parts, is `Merged` from the whole operand entities. Rejected: a list of parents on `Piece`, which would say the same as `Merged`; and refusing to join such steps, when every operation must return one report.
- `join` takes no request length and no inventories, so the caller checks the answer. Rejected: `usize::MAX` as a stand-in for the length, which would refuse that index; and inventories as arguments, which would repeat the check that the caller makes anyway.
- If the second step cuts a body with a tool that the first one made, the caller adds that body to the first report as `Kept`. Rejected: letting `join` take unknown entities of the second report as operands, which hides a mistake.
  Revisit: if operations often end by merging faces they made themselves; add an optional role-picking function to `Report::join` in `crates/kernel/src/join.rs` (cheap to add, existing callers keep working because it is a new function or argument at one call site).
- The operands of a join are the entities the first report gives a fate. One named only as a source of a `Made` entry fails as `First(UnknownSource)`. Rejected: adding the sources to the operands, which would let a first report that forgot that entity's fate through.
- Joining copies the sources and request indices of each made entity it names, which is cubic in the worst case. Rejected for now: a per-join cache, since real operations name few sources. See docs/enhancements.md.

## PR #173 — 2026-12-13

P4-6 `tangent_mismatch`.
- The gap is taken at equal path parameter; rejected nearest point, which needs phase 5's search and hides paths that disagree.
- A gap is measured, never an error; rejected task 29's `BoundaryGap` below the tolerance, which would make the figure useless where it is wanted (patches moved apart).
- A sample with an undefined normal is left out of the angle only and counted in `skipped`; its gap counts. Rejected: leaving it out of both, which hides a gap at a pole or apex. plan.md says only "left out and counted", so this is our reading of it.
- A path with no direction is compared, not skipped as in task 29; the angle does not use the path's direction.
- Normal sense comes from the interior sides, b flipped when `a.interior == b.interior`; rejected flipping when the dot product is negative, which calls a fold smooth.
- The angle is `atan2(|n_a x n_b|, n_a . n_b)` on unit normals; rejected `acos`, which gives 0 for 1e-11 and loses accuracy near pi.
- The sampler of task 29 is shared (`pub(crate)`, derivative order an argument: 1 here, 2 for task 29); rejected copying it, and asking for order 2, which fails where only a second derivative overflows.
- One function returns both numbers; rejected two functions, which would sample twice and could disagree.
Revisit (undefined normals): if a consumer needs `compared` to mean the same for the gap and the angle; change `tangent_mismatch` in crates/geometry/src/tangent_mismatch.rs to count gap samples apart, and the tests that check `compared + skipped`. Cheap.
Revisit (names): `tangent_mismatch` and `TangentMismatch` are provisional until the owner confirms them; renaming touches lib.rs, the module, the tests, usage.md and STATUS.md. Cheap before a release, breaking after.

## PR #174 — 2026-12-13

B2, records. Decision named by the plan: how the record holds a halfedge's side.
- A halfedge record has two `Option` fields, `parent_loop` and `pcurve`, and loading checks that they agree. Rejected: a record enum `side: Side { OnFace {..}, Free }`, which changes the JSON of every halfedge on a face; the plan asks for the fields to be left out when absent.
  Revisit: when the JSON format gets a version; change `HalfEdgeRecord` to the enum in `topology/src/record.rs` and read the old shape too. Breaking again for code that reads the record fields.
- A missing key loads as `None` (`serde(default)`), so a halfedge with both keys missing is free. Rejected: requiring an explicit `null`, which changes no saved file and only moves the error. A halfedge wrongly left free fails `validate_structure()` (its loop no longer closes). Cheap to reverse: it is the serde attribute.
- Two load errors, `LoopWithoutPcurve` and `PcurveWithoutLoop`. Rejected: one mismatch variant, which does not say which field is missing; a `TopologyError`, since the record is wrong, not the body.
- `HalfEdgeSide::Free` loses its `expect(dead_code)`, because `from_record` makes one. Rejected: keeping it, which fails clippy as an unfulfilled expectation.
- `export_body` is not changed to refuse an open body; its doc says so. Rejected: a new `ExportError` variant now, which is breaking (the enum is exhaustive) while B6 replaces the rule.
  Revisit: if B6 slips; add the variant in `step/src/error.rs` and the check in `step/src/export.rs`.
Edit (2026-12-14): `ExportError` is now `#[non_exhaustive]` and has the variant `SolidWithoutVolume` (B7), added on GP's go-ahead as one breaking step; a later variant, such as one for a solid with free edges, breaks nobody.

## PR #175 — 2026-12-13

P4-6, spline tests for `tangent_mismatch`. The spline sphere halves are exact rational quadratic patches, so the oracle is the closed-form sphere, not a fit; rejected fitted patches, whose own error would set the bound. Agreement with `find_surface_creases` uses a surface against itself across its creased knot line, so both measures see the same two one-sided normals.


## PR #176 — 2026-12-13

B2, rules.
- Three new `Fault`s, one per rule: `BoundaryNotClosed`, `WireEdge`, `PinchedBoundary`. Rejected: `LoopNotClosed` (a free halfedge is in no loop; B1 used it as a stand-in), `TwinNotReciprocal` for a wire (the twins are reciprocal), `NonManifoldVertex` for a pinch (true, but it does not name the free halfedges).
- Closure is checked locally: `next` is free and `next.prev` is the halfedge. Rejected: walking each cycle, which needs a visited set to stop on a lasso. The local rule makes `next` a permutation of the free halfedges, so every cycle closes.
- `B` is counted per shell: a free halfedge in the shell of its twin's face, a cycle in the shell of its first halfedge. Rejected: one count for the body, which lets a boundary in one shell hide an error in another. A cycle beside two shells is refused as `EulerPoincare`, not by name (docs/enhancements.md).
- A wire is refused (`WireEdge`), not read as a lone edge. design.md has no wires.
  Revisit: if wires are wanted; they need their own type, and the rule in `check_edges` in `topology/src/validate.rs` goes.
- `PinchedBoundary` is its own check, before `check_fans`. Rejected: leaving it to the fan check, which passes a pinch whose cycles link across the vertex.
- No rule on whether `Vertex::outgoing` or `Edge::halfedge` refers to a free halfedge. Rejected: preferring a free one, so that boundary vertices are quick to find, which every operator would have to keep up with nothing needing it yet.
  Revisit: when B3 or B4 needs to find boundary vertices fast; add the preference in the operators. Cheap: no record changes.
- No rule about geometry: where a free halfedge lies, or what a cycle bounds. Left to `validate()` (B4).

## PR #181 — 2026-12-13

P4-16 part 1, pointwise frames and the double-reflection step.
- A frame along a path has `z` along the unit tangent and `x` along the rule's normal (Frenet N, the fixed direction made square to the tangent, the carried normal), so a profile lies in the frame's `xy` plane as an extrusion's profile lies across its direction. Rejected: `x` along the tangent.
Revisit: if P4-17 or a caller wants the fixed direction as `y`; a swap of axes in `crates/construct/src/frames.rs`, cheap before P4-17 lands, breaking after.
- New `FrameError`. Rejected: new variants on `ConstructError`, which every match on an extrusion's error would then have to handle.
- Frenet's curvature vanishes when `|C''perp| L^2 / 2 <= tol.linear()` (L the domain length): the same form and side as the vanishing rule of `Curve::tangent_from`. Rejected: a curvature threshold in 1/mm, which is not scale-free.
- The double-reflection step is implemented from Wang, Juttler, Zheng and Liu (2008), "Computation of rotation minimizing frames", ACM TOG 27(1), not from any implementation of it.

Edit (2026-12-14): the rejection of new variants on `ConstructError` is relaxed to one wrapper, `ConstructError::Frame(FrameError)`, for the frame errors a sweep meets (GP, 2026-12-14). `ConstructError` is already `#[non_exhaustive]`, so a caller's match has a wildcard whatever is added, and the wrapper has the shape of `Geometry`, `Nurbs` and `Fit`. `FrameError` is made `#[non_exhaustive]` at the same time, since the wrapper freezes its five variants for good. Rejected: one variant per `FrameError` kind (the cost this entry feared), and a separate `SweepError` (it would have to wrap `ConstructError` for the loft's errors). Revisit: if `FrameError` grows kinds a caller must tell apart; promote them in `crates/construct/src/error.rs`, breaking.

## PR #182 — 2026-12-13

P4-16 part 2, frames along a path and the sampling rule.
- Sampling: per smooth piece, 4 equal steps, each halved while one double-reflection step differs by more than 1e-12 rad (`STEP_ERROR`) from two steps through the midpoint, or from two steps through the point `(3 - sqrt 5) / 2` of the way along; or until the chord is within the linear tolerance; at most 2^18 steps. Measured on a two-turn helix against the closed form (angle from Frenet N towards B is phi0 - tau s, tau = c/(a^2+c^2)): uniform steps have error per step ~ kappa^2 tau^3 ds^5/720 and halving divides the total by 16 (a = c = 1: 64 steps 4.6e-6, 128 2.9e-7, 256 1.8e-8); the rule gives 7.0e-11 rad in 1024 steps (a = c = 1), 4.6e-11 in 512 (c = 0.2), 2.3e-10 in 512 (c = 5), 1.0e-11 in 256 (a = 0.01, c = 1), the same far from the origin; 8 turns 2.8e-10 in 4096, 16 turns 5.6e-10 in 8192.
  Rejected: the midpoint probe alone (the rule as first specified). On a helix whose steps and half steps hold whole turns, the tangents and chords at both ends and the midpoint match, the estimate reads 0, and 8 turns were taken in 4 steps with 2.9 rad of error. Rejected: a four-way split as the second probe, which 16 turns defeat the same way, and a bound on the angle between the end tangents, which reads 0 there too. Rejected (plan): samples that follow the sweep's refinement, which would move earlier sections. Rejected: a fixed count per piece or per span, with no error control. Rejected: a count from the tangent's turning alone; the error goes as kappa^2 tau^3, so a steep helix at the same turning per step is 100-1000x worse. Rejected: `STEP_ERROR` = `tol.angular()`, which would make frames move with the tolerance.
Revisit: a path whose twist hides from both probes (enhancements.md), a sweep needing better than ~1e-10 rad per helix turn, or cost from many samples; change `STEP_ERROR`, the probes or add a control-point bound on turning in `accept_step` of `crates/construct/src/path_frames.rs`. Cheap in code, but every rotation-minimising frame changes bits.
- The samples depend on the tolerance as well as the path (the chord rule, and the tangent's own vanishing rule). The plan says "the path alone"; a fixed tolerance per sweep keeps it repeatable bit for bit.
- Frenet and fixed direction are pointwise, refused where asked. Rejected: a whole-path scan at construction, which has no complete rule (a zero of curvature between probes is missed).
Revisit: a sweep that must know before sampling; a check in P4-17's sampling, not here.
- Creases: the lowest break that is a crease, or whose angle cannot be found, decides the error; breaks above it are not looked at. The crease angle is `tol.angular()`, `>=` a crease, 180 degrees included. Rejected: a caller-given angle, pending the owner (enhancements.md).

## PR #183 — 2026-12-13

P4-9 part 1, planar profiles: plane, creases, planarity limit and p-curves.
- Decision: a control point may be out of the plane by strictly under a tenth of the linear tolerance (`PLANARITY_FRACTION = 0.1`, `distance < limit`; equal is refused). Rejected: the whole linear tolerance, which leaves nothing for the p-curve, extrusion and booleans, each of which adds error while the edge must still end within tolerance.
Revisit: if imported flat faces are refused; change the constant in crates/construct/src/profile.rs and its boundary tests in crates/construct/tests/profile_limits.rs. Cheap to reverse.
- The plane is Newell's vector of the outer loop's control polygon, the origin the mean of its vertices; holes are checked against it but do not steer it. Rejected: least squares (needs an eigen solver), minimax (a search), three chosen points (depends on which).
- The normal's sign is canonical: its component of largest magnitude is positive. Rejected: the sign from the outer loop's winding, under which a clockwise outer loop could never be reversed.
- Planarity is tested at control points (a circle through `from_circle`'s), on the pieces after the crease split. Rejected: the exact maximum of an arc's height (a second rule beside P4-1's) and sampling (no bound between samples). Conservative, by up to `sqrt(2)` for a tilted arc; logged in enhancements.md.
- "Joins the ends" is read as a check: each curve's end strictly within the linear tolerance of the next one's start, curves left as given. Rejected: snapping ends (impossible for lines and circles) and merging smooth neighbours (P4-12's job, and recognition).
- The crease angle is an argument of `Profile::new`, as design.md lets the caller give a larger one. Rejected: always `tolerance.angular()`.
Revisit (names): `Profile`, `ProfileCurve`, `ProfileEdge`, `ProfileLoop`, `LoopIndex`, `PLANARITY_FRACTION` and the new `ConstructError` variants are provisional until the owner confirms them; renaming touches profile.rs, error.rs, lib.rs, the tests, usage.md and STATUS.md. Cheap before a release, breaking after.

## PR #184 — 2026-12-13

P4-8 part 1, surfaces of revolution: the types and `revolve_spline`.
- The parameter round the axis is the turn spline's own, P4-1's `AngleMap`: `u_knots` and the circle weights are those of `NurbsCurve::from_circle` for a circle over `[0, angle]`, bit for bit. Rejected: the angle, which no rational surface can follow; keeping it would mean fitting, and the circles would no longer match P4-1's spline circles on neighbouring faces. A `Cylinder` keeps the angle, because its type defines it.
Revisit: no; the surface would have to be fitted, and every face that shares a circle with it would change.
- `u` goes round the axis and `v` along the profile, for every kind. Rejected: the profile in `u` as in extrusion, which disagrees with `Cylinder` (`u` = angle) on the same body.
Revisit: if extrusion changes its order; swap the two in `spline_core` (crates/construct/src/revolve.rs) and in `RevolutionMap::apply`. Cheap until P4-24 relies on it.
- A separate `RevolvedSurface` enum. Rejected: reusing `ExtrudedSurface`, which will never hold `Cone`, `Sphere` or `Torus` (P4-27).
Revisit: cheap; the enum gains variants with P4-27.
- `RevolutionMap::apply` is fallible, with `Geometry(ParameterOutOfDomain)` for an angle outside `[0, turn]`. Rejected: the affine `ParameterMap`, which cannot hold the polar plane map or the turn spline's parameter.
Revisit: no.
- Rows are built as `Q_ij = foot_j + cx_i a_j + cy_i (z x a_j)` from each control point's foot and radial vector, with row 0 copied bit for bit from the profile. Rejected: projecting the control points into the profile plane, which moves the `u = 0` row off the profile, so an offset under the tolerance would not be revolved as given.
Revisit: if a caller needs an exactly planar net; project in `spline_core` and drop the bit-for-bit row.
- A side is collapsed when its end is less than the linear tolerance from the axis (`<`, as `Tolerance::is_zero`). The net is not snapped onto the axis, and the 100x guard band is left to the body operations that make edges (P4-24, P4-26). Rejected: refusing ends between 1x and 100x here, which would refuse sheets the caller may trim; and snapping, which would move the `u = 0` row.
Revisit: if the body operations cannot cope with an unsnapped row; snap in `spline_core`.
- The crossing test on a spline is on its control points: any at or below minus the linear tolerance (`<=`) crosses. Rejected: subdividing until conclusive, which needs a stopping rule. Logged in enhancements.md.
Revisit: if a caller meets a refused curve that does not cross; knot insertion with a depth cap in `Profile::check_crossing`.
- The angle is positive and the axis is signed; a clockwise turn is a turn about the reversed axis, and `TAU` is accepted. Rejected: a signed angle, as P4-7 rejected a signed length.
Revisit: if callers want a signed angle; accept a negative one in `check_angle` and reverse the axis there. Cheap until P4-24 relies on it.
- A turn shorter than the linear tolerance at unit radius still builds its spline: the turn circle is doubled in size until `Circle::new` accepts it, and its control points are divided by the same power of two, which is exact. Rejected: refusing it, since the sweep test is on `r_max * angle`, which a far profile passes.
Revisit: cheap; if `nurbs` gains a turn spline that needs no circle, build it in `Turn::new` and drop the doubling.
- A net control point whose distance from its foot on the axis is more than an `f64` holds is refused with `Nurbs(Overflow)`, though its coordinates fit (a corner of a quarter turn lies `sqrt(2)` radii out). This is stricter than `NurbsCurve::from_circle`, which refuses only a coordinate that does not fit. Rejected: accepting it, since nothing could take its radius.
Revisit: if a caller needs profiles within a factor `sqrt(2)` of the limit; drop the check in `spline_core`. Cheap.

## PR #185 — 2026-12-13

P4-8 part 2, `revolve_line` and `revolve_circle`.
- A line within the angular tolerance of perpendicular to the axis gives a `Plane` (`<`), as one within it of parallel gives a `Cylinder`, with `deviation`. Parallel is tested first. Rejected: exact perpendicular only, which would turn a line off by 1e-12 rad into a cone with an apex a kilometre away.
Revisit: no; the `Plane` is exact in model space and `deviation` says how far off.
- The `Plane` has the start's foot as origin and `x` towards the farther end, and its domain is the swept sector's bounding box widened by the linear tolerance on each side. Rejected: the box itself, since a p-curve on its rim would round out of the domain (import widens for the same reason); and the box of the whole disc, which would be far larger than the face.
Revisit: if the body operations want the plane to be exactly the box; drop the widening in `plane` (crates/construct/src/revolve.rs). Cheap.
- A `Cylinder` keeps the axis as `z`, never flipped, with `v` from 0 to `(d . z) L`, negative for a line against the axis. Rejected: flipping the frame for a line against the axis, which would reverse the angle (the same as PR #153).
Revisit: if P4-24 wants `v` to run with the line; flip the frame in `cylinder` and negate `u` in `RevolutionMap::apply`. Cheap until P4-24 relies on it.
- A line is tested for crossing at its two ends, exactly, and a circle on the arc: at its ends and where its radial direction is away from the profile's side. Rejected: the control points of a circle's spline for the circle, since a corner reaches `1/cos(half arc)` times as far and would refuse an arc that clears the axis; the spline function keeps its test on control points (enhancements.md).
Revisit: no; both tests are exact.
- `revolve_circle` gives the spline surface of the circle's own spline and its map takes the circle's angle, through `AngleMap::from_circle`, to `v`, so `apply` refuses a `t` off the arc with `Geometry(ParameterOutOfDomain)`, where the other kinds pass `t` through. Rejected: giving `v` as the angle, which no rational surface can follow. A `Sphere` and a `Torus` are P4-27.
Revisit: with P4-27; `revolve_circle` returns those types for a centre on the axis.
- A profile with a control point further from the axis's origin than an `f64` holds is refused with `Nurbs(Overflow)`, though its coordinates fit (a corner of a circle of radius 1.5e308 is 2.1e308 from its centre). Rejected: accepting it, as `Line::between` rejected a length that does not fit.
Revisit: if a caller needs profiles within a factor `sqrt(2)` of the limit; drop the check in `Radial::new`. Cheap.
- The sweep is the cone's from `NurbsCurve::from_line`, so its `v` is the line's parameter and a line whose domain ends past `MAX_KNOT` is refused with `Nurbs(KnotOutOfRange)`, after the checks on the profile. Rejected: clamping the domain, which would change the line's parameter.
Revisit: if a caller needs lines with parameters past `MAX_KNOT`; shift the domain in `cone`, and the map with it.

## PR #186 — 2026-12-13

P4-9 part 2, planar profiles: signed area and orientation.
- Area from the p-curves: closed forms for lines and circles, Gauss-Legendre per knot span for splines (`max(16, degree)` points, nodes computed by Newton on the Legendre polynomial). Rejected: the control polygon's area, which is not the curve's. Exact for polynomial splines; rational ones and perimeters are approximate, logged in enhancements.md.
- "Too small to have a sign" refuses `|A| < perimeter * linear`; equal is accepted, as `Tolerance::is_zero` does. Rejected: also refusing equality.
- A loop the wrong way round is reversed; lines and circles take the negated domain `[-b, -a]`, so the point at `-t` is the original's at `t`. Rejected: the same domain, which rounds `a + b` into every point. Splines use `NurbsCurve::reversed` on their own domain (P4-2).
Revisit: if spline loops near the threshold come out with the wrong sign; replace `measure_spline` in crates/construct/src/profile.rs with adaptive quadrature or Bezier closed forms. Moderate: the tests pin the rule, not the rounding.

## PR #187 — 2026-12-13

Task G7 part 1, `Torus::new`. A torus is refused by one rule on the smallest distance from the axis over the `v` domain used, `R + r cos v <= linear`, as `GeometryError::TorusReachesAxis { distance }`, signed so G10 can tell touching from crossing. Rejected: refusing every `r >= R` (refuses pins and rounded shaft ends, which stay on the outer part); a rule on the radii plus an "outer part" flag (two checks, and "outer" is undefined for a shifted domain); a spline there (loses an exact surface); `ExtentBelowTolerance` (wrong cause); reusing `PastApex` (each shape names its own refusal, PR #166).
Revisit: if P4-27 needs a spindle or horn torus; add a separate shape or a spline (docs/enhancements.md, "A torus touching its axis") rather than loosen this rule in crates/geometry/src/torus.rs. Loosening it is cheap in code but makes `normal` fallible.

The axis rule is `<=`: a distance exactly at the tolerance is refused, since the normal rule of task 21 (PR #64) reduces to `rho <= linear` for a torus. Rejected: the extent rule's `<`, which accepts a circle with no normal. `R` below the linear tolerance is `ExtentBelowTolerance` and exactly at it is accepted. Rejected: accepting `R = 0` as a second spelling of the sphere (G6). design.md's "strictly less" is read as refined by the plan's tolerance, not contradicted.
Revisit: if the owner wants `R = linear` refused too; one comparison in `Torus::new`, cheap now, costly once tori are stored.

`Torus::axis_distance(v)` is public, with its rounding order stated, so tests, G10 and P4-27 name the quantity the rule uses. Rejected: private, where each caller re-derives it. The name is provisional (owner question).
Revisit: if the owner prefers another name or private; a rename in torus.rs and its tests, cheap before release.


## PR #188 — 2026-12-13

Task G7 part 2, `Surface` for `Torus`. The torus stores no tolerance: part 1's refusal keeps `normal` defined on every accepted domain. Rejected: storing `linear` as `Cone` does (G5, PR #167), a field no answer depends on that makes otherwise equal tori unequal.
Revisit: if a torus ever accepts a domain touching its axis; store `linear` in crates/geometry/src/torus.rs, which adds a field and changes `PartialEq`. Cheap while tori are stored only in tests.

`v = 0` is the outermost circle and `v` turns toward `+z`. Rejected: `v` measured from the top. ISO 10303-42's convention was not read; owner question.
Revisit: if the standard or G10 needs the other origin; it changes every stored torus domain and p-curve, so it is expensive once G4 and G10 have landed.

A `u` arc is measured at the largest distance from the axis over the `v` domain and a `v` arc at `r` times its length. Rejected: `R` times the `u` length, which refuses a narrow `u` strip on a fat outer patch with a small `R`. Cheap to change (two lines in `Torus::new`).

## PR #189 — 2026-12-13

Task G7 part 3, the torus's exact bounding box. Along a model axis the surface is `rho(v)` times `x cos u + y sin u` plus a term in `v` alone, with `rho > 0`, so every extreme lies on a `v` rim or on a meridian at an end of `u` or at an axis peak; the box is G3's `arc_bounding_box` over those at most ten arcs, with circle.rs unchanged. Rejected: a new revolved-arc routine in circle.rs (a file G6 changes in parallel, and the existing routine covers it); a third copy of the cone's peak search; the hull of the end circles (misses the tube's outer bulge); sampling (not exact).
Revisit: if `arc_bounding_box` takes a signed radius (docs/enhancements.md, "Cone: bounding box"); nothing here changes. Cheap.

## PR #190 — 2026-12-13

Freeze finding profile-rules-1: a reversed full-turn circle whose negated domain is a rounding over a turn keeps the clamp to `-e + TAU`, and `Profile::new`'s doc and usage.md now say so. Rejected: the exact negated domain `[-e, -s]`, which `Circle::new` refuses there and which would break the pinned `end <= start + TAU`; a symmetric full-turn check in geometry, which widens every angular domain (docs/enhancements.md).
Revisit: if a caller needs `-s` in the reversed domain; make `check_at_most_full_turn` symmetric in crates/geometry/src/parameter_range.rs and drop the clamp in `reverse_curve`, changing one existing test. Cheap.

## PR #191 — 2026-12-13

Freeze finding RB-1: `revolve_circle` signs the crossing test to the side of the arc's own point farthest from the axis (among its ends and the two points whose radial direction is along the axis's radial), so a corner control point past the axis no longer refuses an arc that clears it. Rejected: keeping the farthest control point's side (a one-segment arc's corner always reaches further than the arc and lies past the axis when the arc bows towards it). Lines and splines are unchanged: a line's control points are its ends, and a spline is judged by its control points by design.

## PR #195 — 2026-12-13

CI runs the tests with cargo-nextest at opt-level 1 with line tables only (debug assertions and overflow checks stay on), split by crate group: Linux one job, macOS and i686 two each, Windows five, linked with rust-lld and with the build kept out of Defender's scans; doctests run on every platform. A PR that changes only prose docs skips the test and build jobs (check and deny, the required checks, always run), and a new push cancels the PR's run in progress. Measured on this PR: 1:48 end to end (two runs) against 3:33 before. Rejected: hash partitions of the test list (every shard rebuilt all ~130 test binaries, and building is the cost at opt-level 1: 3:41 to 3:43); release builds (drop the checks); dropping i686 (the only 32-bit check); Windows tests only on PRs into main (Windows bugs would surface only at release); larger paid runners.
Revisit: when a crate is added, put it in a group for each OS (the check job fails until then); if one group becomes the slowest job by much, split it the same way; if a file under docs/ other than usage.md starts feeding the build, take it out of the docs-only pattern; in .github/workflows/ci.yml. Cheap to reverse.

## PR #196 — 2026-12-13

Each crate's integration tests build as one test binary: `autotests = false` and one `[[test]]` at `tests/main.rs`, which declares every former test file as a module. Rejected: one binary per file (~130 binaries; building and linking them, not running the tests, is most of CI's time: a clean build of the test binaries at CI's settings on a 14-core Mac with 4 jobs took 56 s wall (cargo 32.5 s) for 133 integration test binaries against 27 s (cargo 23 s) for 11); moving the files into a `tests/<crate>/` subdirectory per crate (same result, every file moves, larger diff).
Revisit: a new file under `tests/` runs only once it is declared in its crate's `tests/main.rs`; the check job's step "Every test file is in its crate's test binary" fails until it is, and also fails for a crate with a `tests/` directory but no `autotests = false`. If one crate's binary becomes the slowest link, split it into two `[[test]]` targets in that crate's Cargo.toml. Cheap to reverse: drop `autotests`, the `[[test]]` and `tests/main.rs`, and turn the `use crate::...` lines back into `mod` lines.


## PR #201 — 2026-12-13

S8a-1, `SignedArea`. A loop's winding will be judged from a signed area with a bound on rounding, `geometry::SignedArea { value, bound }`, certified only when `value > bound` (`<=` refuses, as the `orient2d` filter does). Rejected, as the plan names: replacing arcs by chords, which gives a slot the wrong sign; and PR #72's lowest point on the arcs, which needs the sign of a tangent where two smooth pieces meet.
- `polygon` measures from the first corner and rounds, with a bound from the permanent of the products (Shewchuk's filter analysis, cited in design.md, is the model). Rejected: exact expansions, since `numeric::expansion` is private and arcs round anyway.
- The bound covers the arithmetic on its inputs as given, not `evaluate`'s error in the corners. Rejected: a per-corner evaluation term, which needs an error constant no curve publishes and would judge a different figure from the exact straight rule.
- `winding()` refuses a NaN or infinite value or bound, and a negative bound, which `new` does not check; rejected checking in `new`, which the spec keeps a plain `const fn`.
- `plus` widens by `(1 + 4u)`, not the spec's `(1 + 2u)`: `(1 - u)^3 (1 + 2u) < 1`, and `1 + 3u` is not an `f64`. The polygon bound uses `gamma(n + 4)(1 + 2 gamma(n + 4))` for the spec's `gamma(n + 4)(1 + 4u)`, to cover the permanent as computed. Both are looser, so still sound; tests pin them bit for bit.
Revisit (evaluate): if S3 or phase 5 needs a sign certified for the true curves; add one term where S8a-3 sums a loop's area, and a constant per curve type. Cheap.
Revisit (expansions): if a real thin mixed loop is refused; replace `SignedArea::polygon` in crates/geometry/src/signed_area.rs and make the expansion type public, an API change.
Revisit (name): `SignedArea` in `geometry` is provisional until the owner confirms it; a rename touches lib.rs, the module, the tests, usage.md and STATUS.md. Cheap before a release.

## PR #202 — 2026-12-13

Task G1, part 1, `RigidTransform`.
- A transform is stored as a `Frame`: its axes are the rotation and its origin the translation. Rejected: a 4x4 matrix, which can hold a shear or a scale and drifts away from a rotation as products accumulate rounding; a unit quaternion, since the plan says a `Frame`.
  Revisit: if mirroring or scaling is added (docs/enhancements.md); a separate type next to `RigidTransform`, not a wider one. Cheap to reverse while only `geometry` holds transforms.
- No `Tolerance` argument. `compose`, `inverse` and `apply_frame` rebuild the axes through a crate-private `Frame::rebuilt`. Rejected: rebuilding through `Frame::new` with a tolerance, which can fail only on input a valid transform never produces and would make every caller invent one; keeping the raw product of axes, which drifts with the length of the chain.
- `a.compose(&b)` applies `b` first, then `a` (function composition). Rejected: `a.then(&b)`, which reads left to right but differs from the order of the plan's oracle notation.
  Revisit: if the owner prefers `then`; rename in `crates/geometry/src/rigid.rs` and its tests. Cheap before G2 uses it.
- The only error is `Overflow`. Rejected: a new `GeometryError` variant for the rebuild's `InvalidDirection`, which a valid frame cannot reach; it is passed on with `?`, not mapped and not unwrapped.
- `Overflow` means the rounded result is too large, not that a partial sum was: a sum that comes out non-finite is redone with the input scaled by 1/4 and the result scaled back by 4, which is exact away from the subnormals, and a finite sum is unchanged bit for bit. Rejected: documenting that an intermediate sum can report `Overflow` (a half turn about `(1, 1, 1)` failed on `(0.9 MAX, 0.9 MAX, 0.9 MAX)`, which it maps to itself); summing the largest term last, which still overflows when the origin brings a rotated image past `MAX` back into range.
- Error bounds in the tests are derived, not fitted: `32 eps M` for a point, `64 eps M` for two computed images of one point, `8 eps` for an axis against the exact rational oracle, `4 eps` for orthonormality at any chain length.
  Revisit: once measured worst cases are recorded; tighten the constants in the tests that state them. Cheap.

## PR #203 — 2026-12-13

Task B3, part 1, `Body::remove_face`, in the new `crates/topology/src/boundary.rs`.
- A pair of operators that remove and add one face, with a set form to follow. Rejected: creating free edges one at a time, which passes through states that fail `validate_structure()` (an open chain, a wire edge). The plan's decision.
- The removed face's halfedges are kept and made free, in the same `next` order. Rejected: deleting and rebuilding them, which renumbers halfedges and makes cap-after-remove inexact. Cheap to reverse.
- `remove_face` returns the halfedge its loop named. Rejected: returning `()`, which makes the caller search for the new cycle.
- One error, `EdgeWouldBeWire`, for both ways an edge is left with no face (its other side is already free, or on the same face: a seam or a spur). Rejected: `FreeHalfEdge`, which says the given halfedge is free; `EdgeInsideLoop`, which is about one loop; two variants, which have one remedy, removing the faces together.
- The checks run in a fixed order (hole, lone vertex, only face, wire edge, pinch), all before any change, and the order is part of the contract. Rejected: unordered checks, which make the error for a face with two faults depend on the code.
- The pinch check walks the fan round each vertex of the loop. Rejected: scanning every halfedge for a free one starting there, which is linear per vertex and quadratic over a chain of operations.
- The existing operators get no names for boundaries: `FreeHalfEdge` says enough, and `kill_edge_vertex` on the face side of an open edge returns `VertexHasOtherEdges`, which is true. This closes B1's Revisit and removes the enhancement. Rejected: new variants that tell a caller nothing more.
- `remove_face` has its own code; the set form will not be a wrapper of it, nor it of the set form. Rejected: one path with the single-face refusals in front, which would make this part depend on the set form. A test in the set form's PR will check that they agree.
- No change report from `topology`, since `kernel` depends on it.
  Revisit: if P6-1's callers need to know what was removed; `kernel` would diff two `Inventory` values, with no change in `topology`.
- The code is in a new file, `boundary.rs`. Rejected: `euler.rs`, already long. Cheap to reverse.
- Prior art: none consulted. The open-shell Euler-Poincaré formula is the one in docs/design.md.

## PR #208 — 2026-12-13

Merge queue on gpullela/dev: CI runs once per queued PR or batch, on the PR merged with the branch as it will land. Rejected: requiring every PR head to contain dev before merging (a catch-up commit and a second CI run each time dev moves); merging when behind if the catch-up would change no file the PR touched (the combination is only tested after it lands); our own batching script (the same thing as the queue, with more moving parts).
Revisit: if queue runs are slower than PR runs or the queue stalls; turn the queue off in the ruleset and restore the head-contains-dev check in mergepr.sh. Cheap either way.


## PR #209 — 2026-12-13

Task P4-10, part a: compatible curves with exact knots.
The common domain is the first curve's, so that curve keeps its parameter exactly, as `join` and `with_start` do, and every mapped knot stays within `MAX_KNOT`. Rejected: `[0, 1]` for all, which moves the parameter of a curve that is already right; a domain the caller passes.
Revisit: if a caller needs another common domain; add a `ParameterRange` argument to `make_compatible` in `crates/construct/src/compatible.rs`; cheap, one signature and its callers.
First and last weights must be equal bit for bit, and every weight is divided by the first. Rejected: equal within a relative tolerance, which breaks the boundary that neighbouring loft faces must share bit for bit (P4-13). Unequal end weights are refused until P4-L2.
`make_compatible` returns new curves with the map from each old parameter, and writes no p-curve: `construct` never sees a body, so the body that P4-28 builds stores these curves and takes its p-curves from the surface. Rejected: changing stored curves in place.
Step 9 (dividing the weights by the first again after insertion and elevation) is kept though no input reaches it today: after step 4 no weight is under `f64::MIN_POSITIVE`, and `insert_knot` and `elevate_degree` put each new weight between two old ones, so their 2^52 rescale never fires. No test can reach it through the public API, so a mutant that drops it survives. Rejected: dropping it, which would make the exact end weights rest on how `nurbs` blends weights.
Revisit: if `nurbs` blends weights outside their neighbours' range; then step 9 runs, and a test that reaches it goes in `crates/construct/tests/compatible.rs`.
Prior art: knot insertion and degree elevation are the `nurbs` crate's own (Piegl and Tiller, The NURBS Book, ch. 5). Nothing taken from another kernel.
`ConstructError` and `CompatibleCurve` are `#[non_exhaustive]`; `DomainMap` is not, since it is exactly the affine map between two ranges and callers can usefully build one. Rejected: matching the crate's other types, which are not marked, because adding a variant or a field later would then break callers.

## PR #210 — 2026-12-13

Task P4-10, part b: the knot merge limit (the task's decision).
Knots of the compatible curves closer than `KNOT_MERGE_FRACTION * (d - c)` count as one, `KNOT_MERGE_FRACTION = 2^-44` (about 5.68e-14), with `<` (at the limit they stay two), measured against the common domain's length and applied in `construct`, so `KnotVector` keeps comparing exactly (design.md 487). Rejected: exact comparison (the plan's reason: knots an ulp apart leave a later fit nearly singular); a limit relative to the knots' magnitude, which on a short domain far from zero moves a knot by more than the tolerance; chaining neighbours, which is not transitive and lets a group grow without bound; `2^-40`, the first candidate.
How measured: degrees 1, 2, 3, 4, 5 and 8, three interior knots at L/4, L/2 and 3L/4, the middle one moved by exactly `L * 2^-40`, the largest change over 1001 samples, in exact rationals (a Python script, not in the repository; `knot_limit.rs` repeats it in `f64`). The change is `size * shift * g(p)`, with g independent of L and of the size: 0.10 to 0.28 for a smooth polygon, up to 5.34 (p = 1) for one jumping across the whole model. At a 2^20 mm model, `2^-40` gives up to 5.1e-6 mm, over the bar of a tenth of the default linear tolerance (1e-6 mm); `2^-44` gives at most 3.2e-7 mm. The other half of the plan's reason, the conditioning of a later fit, cannot be measured until P4-13.
Revisit: if P4-13 or an import meets near knots that 2^-44 does not merge (see the enhancement on knots far from zero), or a merge moves a curve by more than a tenth of the tolerance; change `KNOT_MERGE_FRACTION` in `crates/construct/src/compatible.rs` and re-run `knot_limit.rs`; cheap, one constant.
A group of near knots is measured from its lowest knot and takes that knot's value, so the result does not depend on the order of the curves. Rejected: the mean, which rounds and is no input's value; the first curve's knot, which depends on input order.
An interior knot closer than the limit to an end of the common domain is refused (`KnotAtEnd`) rather than merged into the end. Rejected: merging it into the end, which would raise the end's multiplicity past `degree + 1`.
The constant is `KNOT_MERGE_FRACTION`. Rejected: `KNOT_MERGE`, which reads as an action or an absolute distance.

Edit (2026-12-13): the measurement used knots L/4 apart, so `g(p)` also depends on the knot spacing, and 5.34 is not its largest value. At degree 1 the change is about the jump between neighbouring control points times the shift over the spacing. A freeze stress test found 2.2e-10 mm at size 20 with knots 0.0018 of the domain apart. The limit stays 2^-44: a smaller one merges less and only scales the change down. The enhancement "Merging knots has no bound on the change of shape" has the case and the fix, a returned bound.


## PR #211 — 2026-12-13

Task P4-10, part c: ruled surfaces.
A ruled surface is always a `NurbsSurface`, degree 1 in `v` over `[0, 1]`, `v = 0` the first curve. Rejected: a `Plane` for two coplanar lines or a `Cylinder` or `Cone` for two circles, which makes the type depend on a planarity test (P4-Q8 in drafts/phase-4.md, a draft recommendation, also says splines always); `v` over a distance, since two curves have no one distance. This follows design.md (about line 520): the input's type picks the surface, and a spline's shape is not recognised afterwards.
Revisit: if a caller needs a `Plane` or `Cone` from a ruled surface; detect it in a separate function beside `ruled_surface` in `crates/construct/src/ruled.rs`, with no change to `ruled_surface`; cheap.
Two curves that coincide are not refused. Rejected: a new error in `ruled_surface`, since P4-13 and P4-28 hold the tolerance and context to check that sections are apart (enhancements.md).
Prior art: ruled surfaces as in Piegl and Tiller, The NURBS Book (the chapter on construction of common surfaces, recalled, not opened). Nothing taken from another kernel.
The function is `ruled_surface`. Rejected: `ruled`, a bare adjective beside `extrude_line` and `revolve_spline`.

## PR #216 — 2026-12-13

Task G7 part 4, the torus record and STEP. `SurfaceRecord::Torus` holds the constructor inputs and no tolerance; `build` re-runs `Torus::new` with the caller's tolerance. STEP export refuses a torus with the existing `ExportError::Unsupported`, tested in a new file so G6 and G7 do not both edit `export_unsupported.rs`. Rejected: a tolerance in the record (the shape stores none); a torus-specific export error.
Revisit: when G10 writes `TOROIDAL_SURFACE`; remove the refusal arm in crates/step/src/shapes.rs and its test file. Cheap.

## PR #217 — 2026-12-13

Task B3, part 2, `Body::cap_boundary`, and both new operators in the random chains of `tests/euler.rs`.
- `cap_boundary` takes the free halfedge and a `FaceGeometry` (the surface and one p-curve per halfedge, in `next` order from that halfedge), the plan's inputs in an existing type. Rejected: a new argument type, which would repeat `FaceGeometry`.
- A cap's `same_sense` starts `true`, and `set_face_sense` changes it, as for MVFS. Rejected: a field on `FaceGeometry` (public fields, so a breaking change for every `make_edge_face` caller); a `same_sense` argument; copying the neighbour's sense, which says nothing about the cap's own surface.
  Revisit: if callers forget to set the sense; add a `same_sense` argument, a breaking change to `cap_boundary` and its callers.
- The cap joins the shell of the face beside the halfedge given, at the end of its face list. Rejected: a shell argument, which could disagree with the body.
- The loop is inserted before the face, and if the face cannot be made the loop is removed again; one path for any error, so the `IdsExhausted` tests also cover `ArenaFull`, which the public API cannot reach. An ID used by a refused cap is not given back, as for the other operators. Rejected: reserving both IDs first, which `IdSource` has no call for.
- The chains in `tests/euler.rs` predict `remove_face` from the rules in the test, scanning all halfedges for a free start rather than walking the fan as the code does, so that the prediction does not share the code under test. Seeds go from 40 to 60 so that each new operator succeeds more than 50 times.

## PR #218 — 2026-12-13

Task S1, `Body::invert`: turns the whole body inside out in one step. The whole-body rule is already recorded, in the 2026-12-12 Edit of PR #72's entry. Sources: design.md's DCEL and inversion sections, and Mäntylä (1988) for the operator structure.
- A halfedge takes its twin's old origin and swaps `next` and `prev`, and an edge's own halfedge and a vertex's outgoing halfedge become their twins. Rejected: leaving `Edge::halfedge` as it was, because design.md says it runs along the curve and `validate()` would read every p-curve from the wrong end. Also rejected: picking the edge's halfedge by comparing the curve's start with vertex positions, which uses geometry for a question of structure. The plan's bullet does not mention the edge and vertex links.
  Revisit: if the owner wants the plan's bullet reworded to match (protected file). Cheap to reverse: one file, crates/topology/src/invert.rs.
- A `Body` method in its own file, `src/invert.rs`, returning `Result<(), TopologyError>`, and every read happens before any write. Rejected: putting it in `euler.rs` (already long); a free function (operators are `Body` methods); returning an inverted copy (new handles and IDs); an infallible method using `expect` (a panic in library code); validating first (no operator does a full pass); snapshot and rollback (it would undo writes that cannot have started).
- Three read places: each twin, each vertex's outgoing halfedge and each edge's halfedge. Faces come from the face list, so a dangling `Loop::face` is not an error. Rejected: following `loop.face` to find faces, which adds a failure place for a link `invert` does not need.
- No "inverted" flag on `Body` and no change report. Rejected: a flag, because the senses already say it and a flag would need a record field. Also rejected: returning P6-1's report, because `Report` is in `kernel`, which depends on `topology`.
  Revisit: if a feature step exposes inversion on its own; wrap it in `kernel`, with no change to `invert`.
- Whole body only, so one shell cannot be turned over on its own.
  Revisit: if import repair needs one shell turned over; add `invert_shell(shell)` beside `invert` in crates/topology/src/invert.rs, which is additive. The entry is in docs/enhancements.md.

## PR #219 — 2026-12-13

Task B3, part 3, `Body::remove_faces`.
- `remove_faces` returns `()`. Rejected: returning the new shells or cycles, which no task needs yet.
  Revisit: when phase 5 needs the new cycles; a return value is a breaking signature change to `remove_faces` and every caller.
- A shell that falls apart keeps its handle and ID for the part with its first remaining face; each other part gets a new shell, in the order of its first face. Rejected: making every part new, which renames a shell that kept faces; refusing, which the plan rules out.
- Every surviving free halfedge is relinked to the free halfedge that starts where it ends: B2's rule of one free halfedge per vertex taken as the definition, after a `PinchedBoundary` check that makes it well defined. Rejected: splicing cycles edge by edge, which needs a case for each way two boundaries meet.
- The whole result is planned first, the new shells (the only step that can fail) are made next, and only then is anything removed, in storage order. Rejected: removing as it goes and undoing a half-done removal on failure.
- A vertex goes only if a removed halfedge started at it or a removed face's lone-vertex loop named it, and nothing left starts there. Rejected: removing every vertex that nothing left uses, which would also remove a vertex the call never touched.
- `remove_faces(&[f])` and `remove_face(f)` agree wherever the latter succeeds (same handles, same record); a test checks every accepted face of six bodies. They stay separate code (decided in part 1).

## PR #220 — 2026-12-13

`tests/invert_free.rs` keeps its own copy of B2's `Table` helper. Rejected: moving it into `tests/support/mod.rs` now, which would edit B2's test file while B3 plans that module.
Revisit: when B3's `tests/support` lands, switch to it; test-only and cheap.

## PR #224 — 2026-12-13

B4 part 1, body kind in bodies and records. The kind is stated on the body and never inferred, and whether the body has free halfedges is computed. Rejected: inferring the kind from free edges, because a solid with a gap would quietly become a sheet; deriving free edges from the kind.
`Body::set_kind` cannot fail and checks nothing. Rejected: refusing `Solid` while free halfedges exist, because that forbids building a solid face by face with its kind set first. The check belongs to `validate()` (part 2).
Revisit: if callers keep forgetting to set a sheet after opening a body; a checked setter beside `set_kind` in crates/topology/src/body.rs. Cheap, additive.
`from_record` loads the kind and does not check it, so an open solid loads. Rejected: refusing an open solid on load, because B2 loads open records, B5 will read open shells and repair needs broken solids to load.
Revisit: when import repair lands; a check in `from_record` in crates/topology/src/record.rs. Cheap to add.
`BodyRecord::kind` is a plain `BodyKind` field with `serde(default, skip_serializing_if)`, placed right after `last_id`, so a solid's JSON is unchanged byte for byte. Rejected: `Option<BodyKind>`, which gives a solid two spellings; a format version, which is not needed because the JSON makes no format promise. The cost is that `BodyRecord` struct literals break once (two in the repo).
`BodyKind` has two variants and is non-exhaustive. Rejected: `Wire` and `Compound` now, because design.md has neither. Adding one later is not breaking.
B4 is split into two PRs, kind and record first and the `validate()` check second, because its tests came to about 1900 lines, too many for one review. Prior art: none consulted.

## PR #225 — 2026-12-13

B4 part 2, `validate()` against a solid's free halfedges. A sheet with no free halfedge is allowed (plan).
The fault is one `FreeEdgeOnSolid` on the edge of the first free halfedge in storage order. Rejected: naming the halfedge, because the plan says the edge; one fault per free edge, or a count, because a `ValidationError` is one fault at one entity, as for every other check; the lowest stable ID, which stays the same across a save and load but differs from every other check, all of which report in storage order.
Revisit: if a caller needs the same edge named before and after reloading a body whose slots were reused; replace the `find` in `check_kind` (crates/topology/src/validate.rs) with a `min_by_key` on stable ID. Cheap to reverse.
The kind is checked after `validate_structure` and before winding. Rejected: winding first, which would make the answer for an open solid depend on its p-curves; a check inside `validate_structure`, which the plan keeps free of the kind.
There is no separate check that a sheet's faces agree on the front. It follows from twins running opposite ways (`InconsistentWinding`) and from each loop winding about the side its sense gives (`WrongLoopWinding`). Loops whose winding that check skips are left unjudged, as for a solid. Rejected: comparing normals across edges, which is geometry and fails at creases. The limit is listed in docs/enhancements.md.
B3's `remove_face.rs` asserts that open bodies validate change here: as a solid they fail with `FreeEdgeOnSolid`, as a sheet they pass. Rejected: amending B3 before it merges. That is still an owner question, and it is cheap either way.
Prior art: none consulted.

## PR #226 — 2026-12-13

T1, part 1. `Tolerance::with_linear_at_least` returns a `Result` and refuses a value that is not positive and finite, even one below the tolerance; a larger value is used as given and a smaller or equal one gives back `self`, so the result is always one of the inputs. Rejected: an infallible helper that treats bad input as the session's, which hides a corrupt value; an `Option<f64>` parameter, which mixes "absent" into a numeric helper.
Revisit: if every caller already holds a checked value; make it infallible in crates/numeric/src/tolerance.rs. Cheap, a signature change.

## PR #231 — 2026-12-14

CI runs rustdoc with warnings as errors in the `check` job, and the suite in release mode in one Linux job. Rejected: release runs on every platform, which adds several jobs for the same case counts; a separate rustdoc job, which would not be covered by a required check.
Revisit: if a release-only fault shows up on another platform; add `--release` entries in .github/workflows/ci.yml. Cheap.


## PR #234 — 2026-12-14

B5, STEP import of open shells. A free halfedge has no entity in the file, so
no name: it gets a new ID above every restored one (highest name plus 1, 2,
...) in the order its edge is first met, and with fresh IDs it comes after
every entity of the file. Rejected: packing a second ID into the `EDGE_CURVE`
name (`rcad:<edge>:<free>`), which other tools would not keep and which would
read as no name, sending the whole file to fresh IDs.
- A two-sided sheet reads as a sheet with both faces. Rejected: merging the
  two faces into one with a boundary, a repair nobody asked for.
- A pinched boundary is `ImportError::Invalid { fault: PinchedBoundary,
  keyword: "VERTEX_POINT" }`, found while linking the free cycles. Rejected: a
  new `ImportError` variant; leaving it to `from_record`, which names only the
  shell.
- No room above the highest name for the free halfedges: fresh IDs for the
  whole body, as design.md says for unusable names. Rejected: failing with
  `TopologyError::IdsExhausted`, since the source is not exhausted.
- The kind comes from the model (`SHELL_BASED_SURFACE_MODEL` is a sheet on
  either shell type, `MANIFOLD_SOLID_BREP` a solid). Rejected: deriving it from
  free edges, which would read a closed surface model as a solid.
Revisit: if a free halfedge's ID must survive a round trip, write the IDs in a
side entity; a change in `crates/step/src/import/assemble.rs` only, cheap now,
but B6's golden files would change once they exist.

## PR #235 — 2026-12-14

T1, part 2. A linear tolerance only, as `Option<f64>` fields on `Vertex` and `Edge`. Rejected: a whole `Tolerance` per entity, since nothing uses a per-entity angle; a side table, which can fall out of step with the arena.
Revisit: if a per-entity angular value is needed; change the field to `Option<Tolerance>` in crates/topology/src/entities.rs and the records. Breaking for both.
- A setter stores a value below the session's as given. Rejected: dropping it to `None`, which needs the session tolerance the body does not have, and loses the value if that tolerance later changes.
  Revisit: if stored values must stay minimal; normalise in `set_vertex_tolerance` and `set_edge_tolerance` in crates/topology/src/body.rs. Cheap.
- `from_record` refuses a bad value with `LoadError::InvalidTolerance(id)`, before the edge's curve is built. Rejected: loading it as `None`, which hides a corrupt file.
- The record field is public and declared last; JSON leaves it out when `None`. Rejected: `#[non_exhaustive]` on the records, which would forbid the `step` crate's struct literals.
  Revisit: if records keep gaining fields; mark them non-exhaustive and add constructors, which breaks every literal.
- The plan's split and merge rule is documented, not implemented: no operator splits an edge or merges entities yet (enhancements.md).

## PR #236 — 2026-12-14

P4-11, lining up sections.
- Twist = sum of squared distances between corresponding joints (first control points; an open section also its last), compared exactly as the greatest `sum a_j . b_j` with `numeric::compare_dot_sums`. Rejected: a sampled measure along whole curves, which depends on speed and sample positions and cannot be compared exactly.
- Ties are exact: the smallest forward shift wins, so the given start is kept on a tie, and an open section keeps its order. Rejected: any tie-break that depends on rounding, that is an `f64` comparison or a tolerance band with an index rule; and the lexicographically least start, which is arbitrary and overrides the caller's start. Along one smooth segment an exact tie cannot be computed, so near-ties are refused as `AmbiguousStart`, not broken.
  Revisit: if callers want near-ties broken; prefer the point nearer to the given start, in `crates/construct/src/sections/smooth.rs` only (enhancements.md).
- Each section is lined up with its already-lined-up predecessor. Rejected: all against section 0, which turns wrongly once a loft bends past a right angle.
  Revisit: cheap to reverse; pass 2 of `line_up_sections` only.
- Closed sections are oriented by vector area, by the Gauss-Legendre rule of `profile.rs` (made `pub(crate)`, no second quadrature); within the angular tolerance of a right angle is refused, equal accepted. Rejected: P4-9's per-profile sign, which is fixed per profile and so not comparable across sections, and sections need not be planar.
- Open sections choose between given and turned by the joint measure. Rejected: chord direction, which adds a right-angle band where the joints pair clearly.
- The exact sums live in `numeric` on its `exact::Int`. Rejected: a second exact arithmetic in `construct`.
  Revisit: a float filter before the exact sum if profiling asks; `crates/numeric/src/dot_sums.rs` only, callers unchanged (enhancements.md).
- One smooth closed segment starts at the nearest point to the previous start after moving both arc-length centres together. Rejected: the raw nearest point, which turns an oblique cylinder half a turn, and the control-point mean as centre, which depends on parameterisation and knot layout.
  Revisit: if a case needs the raw point; one line in `smooth.rs`.
- Smoothness of a one-segment closing joint is whatever `with_start` accepts (`Crease` leaves the start). Rejected: a separate angle test in `construct`, which can differ from `with_start` in the last bit.
- Lining up comes before `make_compatible`, since moving a start moves knots; P4-13 calls it first.
- `LineUpOptions`, `LinedUp`, `SectionChange` and `StartMove` are `#[non_exhaustive]`, with `Default` and `with_as_given` for the options and `SectionChange::new`, so they can grow without breaking callers. Rejected: leaving them open, because public types that may grow should be non-exhaustive; it cost the tests' struct literals, which moved to the constructors (test-changes.md).

## PR #237 — 2026-12-14

P4-13 part 1: `Parameterization::parameters_from_distances` in `fit`. No alternative was recorded at the time.
- P4-13 computes the parameters across sections once for all segments, from distances it measures itself between sections (rows of weighted points), so `fit` takes the distances. `Parameterization::parameters` (points) now measures the steps and calls it, so there is one weighing, summing and normalising routine, and the two cannot differ in the last bit.
- A distance that is NaN or negative is the new `FitError::InvalidDistance { index }`; zero or `-0.0` is `RepeatedPoint` at the point after it; infinite is `Overflow`; no distances is `TooFewPoints { count: 1 }`. Existing variants are reused where the point-based call gave them.
Revisit (names): `parameters_from_distances` and `InvalidDistance` are provisional until the owner confirms them; renaming touches crates/fit/src/parameters.rs and error.rs, the tests, usage.md and construct's loft.rs. Cheap before a release, breaking after.

## PR #238 — 2026-12-14

P4-13, lofted surfaces. Each column of control points is interpolated in
weighted coordinates `(w x, w y, w z, w)`. Rejected: interpolating positions and
weights separately, which does not reproduce circles.
- A section distance is the largest distance between corresponding control
  points. Rejected: sampling the curves, which costs evaluations and a choice of
  sample count.
  Revisit: if sections of very different weights give poor parameters; change
  `section_distances` in crates/construct/src/loft.rs, cheap.
- A loft scales every section with `make_compatible`, so its end weights are
  exactly 1 and neighbouring faces share a boundary bit for bit. Rejected: keeping
  the caller's scale of each section, which gives up the exact end weights.
- Errors from `make_compatible` and `fit` are passed on as they are. Rejected:
  wrapping them with the segment or column, a new variant for little gain.
  Revisit: if callers cannot find the failing segment of a large loft; add a
  variant or field and a `map_err` in crates/construct/src/loft.rs.

A loft is one `Loft` made of `LoftPiece`s, read with `Loft::pieces()` (owner,
2026-12-14). Rejected: returning `Vec<Loft>`, which pushes stitching and
end-condition bookkeeping onto every caller. Also rejected: giving the four
`LoftPiece` fields a whole-loft meaning (concatenated surfaces, one global `v`,
only the outer ends collapsed), which breaks the per-piece 0..1 `v` that the
tests assert; and keeping the first piece's values in those fields next to
`pieces()`, which is ambiguous and misleading.
Revisit: if callers mostly want one flat surface list; add an accessor over the
pieces, which breaks nobody.

`LoftOptions`, `Loft` and `LoftPiece` are `#[non_exhaustive]`; `LoftOptions` is
built with `Default` plus `with_degree` and `with_parameterization`. Rejected:
public fields with struct literals, because a public type that may grow must not
break its callers.

P4-14, sharp sections and points. A sharp flag on the first or last section is
`SharpEndSection`, and a point anywhere but the ends is `InnerPointSection`.
Rejected: ignoring the flag at an end, which hides a mistake.
- The curves of each segment are made compatible once across every piece, so a
  sharp section is one curve for both neighbours and the shared row is equal bit
  for bit. Each piece then carries the knots of the others. Rejected: removing the
  surplus knots after fitting, which loses the equality unless both sides are
  reduced together.
  Revisit: if a loft with very different pieces is too large; knot removal after
  `fit_piece` in crates/construct/src/loft.rs, with both sides of a shared row
  reduced together.
- A point end is marked with `LoftSection::point` and is not detected from a
  curve whose control points lie within tolerance of one point. Rejected:
  detection, which gives two ways to say one thing and a tolerance to choose.
- After a first point, the `index` in a `make_compatible` error counts curve
  sections, one less than the row index. Rejected for now: mapping it with a
  `map_err`, which changes the number a caller sees.
  Revisit: if callers are confused by it; one `map_err` in `loft_sections`.
- `InvalidDegree` and `NonPositiveWeight` do not name the piece. Rejected: a
  piece index field on both, breaking for a `match` that lists the fields.


## PR #239 — 2026-12-14
`CollapsedSides` is `#[non_exhaustive]`, built with `CollapsedSides::new(v_start, v_end)` and `Default`, per the owner. Rejected: leaving the public fields open to struct literals, because a type that may grow (more collapse information) would break every caller. A breaking change to API already on dev, flagged in the PR.
Revisit: if collapsed sides stay two numbers for good; the type could go back to plain fields in construct/src/revolution.rs, at the cost of breaking callers that already use `new`.

## PR #240 — 2026-12-14
The sharp-section oracle "without the flag, the surface is smooth at that section" is checked with `geometry::tangent_mismatch` (P4-6) along the shared section, as the plan names it; with the flag the gap is exactly zero and the angle is the polyline bend, at scales 1e-3, 1 and 1e3. Rejected: keeping `nurbs::find_surface_creases` with the one-sided `S_v` as the only check, which was a stand-in while P4-6 was not in the branch and does not measure the angle the plan asks for.
Revisit: if `tangent_mismatch` changes its measure; the five tests in `crates/construct/tests/loft_sharp_mismatch.rs` follow it, no code change.

## PR #241 — 2026-12-14

P4-20, the genus operator: `kill_face_make_handle` and `make_face_kill_handle`.
- Decision: the operators work within one shell. Rejected: also joining two shells through a face, as Mäntylä's KFMRH does, which no task needs (plan.md P4-20). Two faces in different shells are `DifferentShells`, and a hole whose removal would leave the shell in two parts is `ShellWouldSplit`.
Revisit: when sewing or P5-1's counting must join shells through a face; a second pair of operators in crates/topology/src/genus.rs, leaving the first pair as it is (enhancements.md, "The genus operator works within one shell"). Cheap, since it adds API. Rejected there: a flag on the existing pair, which would widen operators named for handles.
- The four new `TopologyError` variants are `SameFace`, `DifferentShells`, `NotInnerLoop` and `ShellWouldSplit`, decided by the team: the enum is `#[non_exhaustive]`, so adding them breaks no caller (names panel, 2026-12-14). Each names a state of the inputs, as `CornersInDifferentLoops` does, except `ShellWouldSplit`, which names the outcome the caller avoids, as `EdgeWouldBeWire` does. Rejected: `FaceIntoItself` (names an outcome, not the inputs), `ShellMismatch` and `FaceNotInShell` (neither says which shells are compared), `NotAHole` and `LoopIsOuter` (`NotInnerLoop` pairs with `NotOuterLoop`, and the face field is `inner`), `ShellDisconnected` and `ShellNotConnected` (suit a check after the change, and this one runs before), and reusing `NotAnotherHole`, which means something else.
- The `Display` of `NotInnerLoop` says "inner loop", not "hole", to agree with the variant. The codebase uses both words, "hole" in `FaceHasOtherLoops`, `NotAnotherHole` and `kill_edge_make_hole`, and "inner loop" in the face's field; the variant follows the field.
Revisit (names): `SameFace`, `DifferentShells`, `NotInnerLoop` and `ShellWouldSplit` are provisional until the owner confirms them; renaming touches error.rs, genus.rs, the tests, usage.md and STATUS.md. Cheap before a release, breaking after.
- The S2 entry's "Revisit: when P4-20 adds the genus operator" is now met. The through hole is not built here: enhancements.md moves it to P4-23.

## PR #242 — 2026-12-14
A root CHANGELOG.md, one line per PR, links docs/decisions.md; chosen at GP's request. Rejected: renaming decisions.md to CHANGELOG.md, since the guard and scripts name it and its entries record rejected alternatives and Revisit lines, which a changelog line does not.
Revisit: if the two files drift into repeating each other; merge them by one rename plus script changes (guard.sh, openpr.sh, CLAUDE.md).

## PR #244 — 2026-12-14
P4-15 part a: `loft_with_ends(&[LoftSection], &LoftEnds, LoftOptions, Tolerance) -> Result<Loft>`, with `LoftEnd`, `EndDerivatives` and `LoftEnds`, all `#[non_exhaustive]` (constructors and setters, `Default`). A loft returns one `Loft` and the ends apply only at its outer ends; sharp sections stay plain creases. Rejected: `Vec<Loft>` (GP's answer on P4-14/P4-15, 2026-12-14). Each piece's degree counts the derivatives at the ends it touches (default `min(3, m+s+e-1)`); `InvalidDegree` is checked against `m+s+e-1` per piece and `TooManyEndDerivatives` against that piece's degree.
Derivatives at a point end section are refused as the new `EndOnPoint { end }`: a point has no control points to carry the vectors. Provisional.
Rejected, the author's own (no source gives them): `LoftEnds` inside `LoftOptions` (it would make the options non-`Copy`); one uniform degree raised across all pieces; derivatives at sharp sections; vectors for a point end with apex meaning; keeping the input as `Vec<Vec<NurbsCurve>>`, which cannot express sharp sections.
Revisit: `EndOnPoint`, if apex end conditions are wanted; relax the one check in `crates/construct/src/loft.rs`, no public name changes. Revisit (names): the three type names follow the plan's "end conditions" wording; a rename touches `loft_with_ends` and `end_derivatives_from_surface` (part b) together.

## PR #243 — 2026-12-14
P4-12: match points are parameters in the segment's own domain, not positions in space. Rejected: positions in space, which need a search and a tolerance. Public names `MatchPoint`, `MatchPoints` (a `#[non_exhaustive]` newtype over `Vec<MatchPoint>`) and `split_sections_at`; rejected: `SectionCut`/`SectionCuts`/`split_sections`, and `SplitPoint`/`SplitPoints` (the reason is the author's own, not from the panel), and a public `points` field instead of a newtype (breaks when the list grows). The function returns a plain `Vec`, since there is nothing extra to report; rejected: a result struct.
Points are strictly increasing, the end of segment k and the start of k+1 being one place (listing both is `MatchPointsNotAscending`); a piece must be strictly longer than the linear tolerance; the smooth test is angle `<` the angular tolerance, so a crease is `>=`; the crease check runs before the length check, section by section. The ordering of checks and the strict/non-strict choices are the author's, not taken from an earlier note.
Revisit: the piece length is a chord sum, so a whole closed segment cut at one point is refused as `PieceTooShort`; two chords per part would fix it (docs/enhancements.md); one change in `crates/construct/src/sections/split.rs`, no public name changes. Revisit (names): the public names follow the plan's own words ("matching points"); P4-L1 returns the same `MatchPoints`, so a rename after that lands touches both.


## PR #245 — 2026-12-14
B6: STEP export chooses the shape by body kind and boundary. A sheet is a `SHELL_BASED_SURFACE_MODEL` on `MANIFOLD_SURFACE_SHAPE_REPRESENTATION`, its shell an `OPEN_SHELL` if the body has a free halfedge and a `CLOSED_SHELL` otherwise; a solid is a `MANIFOLD_SOLID_BREP` on a `CLOSED_SHELL`. A two-sided sheet that `is_sheet` recognises keeps today's output, so the existing goldens do not change. A solid with a free halfedge is written as a closed solid, as before; it is invalid and `validate` reports it (docs/enhancements.md).
Rejected, the author's own (no source gives them): a new `ExportError` variant for a solid with free edges (the enum is exhaustive, so a new variant breaks callers); a `MANIFOLD_SOLID_BREP` on an `OPEN_SHELL` (invalid in the schema); making `is_sheet` irrelevant here (that is B7, and it would change the sheet golden); removing the two-sided special case.
Revisit: refuse a solid with free edges once `ExportError` can grow; one check in `crates/step/src/export.rs` plus the new variant (docs/enhancements.md, option 2).

Edit (2026-12-14): the enum is now `#[non_exhaustive]` (B7), so the variant for a solid with free edges, if wanted, is not breaking. B7 added one variant, `SolidWithoutVolume`, for a solid whose faces all lie on one plane, and did not take up the free-edge case.

## PR #246 — 2026-12-14
G6 part 1: `Sphere::new(frame, radius, u_domain, v_domain, tolerance)` and `impl Surface`, with the exact bounding box. G5's decision applied: the sphere stores the linear tolerance, and `normal` is undefined where `radius * cos(v) <= linear`. Rejected: comparing `v` with the exact pole, since `cos(pi/2)` is not 0 in `f64`.
- A domain may reach `±pi/2` and not one float past it, no slack. Rejected: the cone's slack past the apex; a pole is a constant, so no division rounds, and past it `cos(v)` is negative and the normal would reverse (the author's own).
- New `GeometryError::LatitudeOutOfRange { domain }`. Rejected: reusing `AngleOutOfRange`, whose message names the 8192 rad limit of longitude (the author's own). The enum is not `#[non_exhaustive]`, so the variant is breaking for an exhaustive `match`; `PastApex` and `TorusReachesAxis` were added the same way. Provisional name.
- A radius of zero is `ExtentBelowTolerance`, as for `Circle`. A face whose widest circle of latitude is at most the tolerance is refused the same way, since its normal is undefined everywhere. Rejected: `InvalidRadius` for zero; accepting such a face (the author's own).
- The bounding box is exact, from arc boxes over the rims and meridians as for the torus. Rejected: the cube `origin ± radius`, which `check_surface` flags as loose for a patch.
Revisit: the pole rule's tolerance is stored per sphere; if tolerance moves to the face, change `Sphere::new` and `normal` in crates/geometry/src/sphere.rs. Not done here: `SurfaceRecord::Sphere`, the STEP export refusal, and the whole-sphere body (P4-18, P4-19); G6 stays unticked.

## PR #247 — 2026-12-14
S8a: a loop of lines, `Circle2` arcs and `Ellipse2` arcs is judged by its signed area with a bound on rounding: the polygon through the starts of its pieces (`SignedArea::polygon`), plus `Circle2::chord_area` / `Ellipse2::chord_area` (the area between an arc and its chord, `start x quarter * (sweep - sin sweep) / 2`) for each arc, negated for a halfedge running against its edge. An area `<=` its bound is the new `Fault::LoopTooThin`. Rejected, from the plan: replacing arcs by their chords, which gives the wrong sign for a lens or a two-arc disc (the polygon has no area), and PR #72's lowest point on the arcs, which needs the sign of a tangent where two smooth pieces join.
- Straight loops and a loop of one circle or ellipse keep their exact rules. Rejected: sending them through the area too, which would refuse thin straight loops that `orient2d` decides exactly.
- `LoopTooThin` is a new variant of the `#[non_exhaustive]` `Fault`, after `DegenerateLoop`; the name is confirmed by the name panel, 2026-12-14. Rejected, the author's own: reusing `DegenerateLoop` (already taken for a straight loop that encloses no area, and a caller could not tell an area of exactly zero from one that is not certified), and `ZeroAreaLoop` (the test is area `<=` the bound, not `== 0`).
- `chord_area` is public on `Circle2` and `Ellipse2`, returning `SignedArea`; names confirmed by the name panel, 2026-12-14. Rejected, the author's own: `segment_area` (clashes with the `pub(crate)` constructor `SignedArea::segment` and with the landed comment in crates/geometry/tests/signed_area.rs naming `chord_area`), `signed_area()` (misleading, as the method is the area between one arc and its chord, not the whole piece), a free function in topology (it needs the private `quarter` of `Circle2`), and a `Curve2` trait method (only two types have it).
- The bound on a chord area (docs on `SignedArea::segment`) is the author's own analysis: the error of `sin` is taken as one ulp, `Delta - sin Delta` is not expanded in a series for small sweeps, so a very thin arc carries a bound near `u |Delta| |start x quarter|`.
- No dependency was added: topology does not use `nurbs` until S8b. The oracle "each arc written as a rational spline gives the same sign" belongs to S8b, as splines are still skipped.
- Existing tests changed: two half-disc tests, in test-changes.md.
Revisit: a real thin mixed loop refused (enhancements.md, "A signed area refuses some real thin loops"); exact polygon part and a series for small sweeps, in crates/geometry/src/signed_area.rs (one function). Revisit (names): a rename of `LoopTooThin` or `chord_area` touches validate.rs, circle2.rs, ellipse2.rs, the tests and usage.md; cheap before a release, breaking after.

## PR #250 — 2026-12-14
P4-15 part b: `end_derivatives_from_surface(end, section, neighbour, paths, across, curvature, tolerance) -> Result<EndDerivatives, ConstructError>`, with new `ConstructError::PathCountMismatch { expected, found }` and `SectionOffSurface { segment, parameter, gap }`. Its result is what `loft_with_ends` takes. All names are provisional; the plan names only "a helper".
- `across` is a fixed `(du, dv)` in the neighbour's parameters, per unit of the loft's `v`, so `D1 = a S_u + b S_v` and `D2 = a^2 S_uu + 2ab S_uv + b^2 S_vv` are derivatives of one curve on the neighbour and matching them gives G1 and G2. Rejected: a model-space direction normal to the boundary, which is no curve's derivative on the neighbour (the author's own).
  Revisit: a boundary that is not along a parameter line needs a varying direction; take `across` as a `Curve2`, an added function in `crates/construct/src/loft_neighbour.rs`.
- The helper takes `end`: the neighbour lies before the first section and after the last, so the one-sided partials and the side at a domain end depend on it. Rejected: a rule blind to the end, wrong at `Last` where it asks for the side outside the neighbour (the author's own).
- A zero or non-finite `across` is `Geometry(InvalidDirection)`. Rejected: a new variant, one more name for a case the geometry error already names (the author's own). Revisit: if the owner wants its own name; one variant and one `return`, breaking for an exhaustive `match`.
- Options are `EndSurfaceOptions { pub curvature: bool }`, `#[non_exhaustive]`, `Copy`, `Default` (tangent only), `with_curvature(bool)`, passed before `tolerance` (GP's call, 2026-12-14); the field is public as in `LoftOptions`. Rejected: a plain `curvature: bool` argument (GP's call); the names `NeighbourOptions` and `SurfaceEndOptions` (the author's own).
- Vectors are solved at each segment's Greville abscissae, one square solve, exact where `W D` is in the section's space and an interpolant elsewhere (docs/enhancements.md has the measured mismatch). Rejected: least squares over more samples, which needs a sample-count rule (the author's own).
- The helper neither joins segments nor checks a tangent's length: `loft_with_ends` judges both. Rejected: snapping in the helper, which would hide a crease in the neighbour. The section is checked against the neighbour at the sites only, `gap < linear` passes, `gap >= linear` is `SectionOffSurface`. Rejected: trusting the caller's paths; checking between sites (the author's own).
- `loft_ends::greville` is `pub(crate)` so both lofts use one site rule. Rejected: a second copy.
Revisit (names): the helper and the two errors follow the plan's wording only; a rename touches `loft_with_ends`'s docs and `crates/construct/src/loft_neighbour.rs`.

## PR #248 — 2026-12-14
P4-17 part 1: `sweep(profile, path, rule, limits, tolerance) -> Result<Sweep, ConstructError>`, with `SweepLimits`, `Sweep`, `SweepStop` and the `ConstructError` variants `Frame(FrameError)` and `SweepToleranceNotMet { reason, achieved, tolerance, sections }`. The fold refusal (`SweepFolds`) is part 2. New names, from the review panel: `SweepLimits::new(tolerance)` with `with_max_added_sections`, fields `max_added_sections`, `max_sampled_error` and `section_parameters`, and `Sweep.loft: Loft` (a sweep has one piece, so the surface is `loft.pieces()[0]`). `achieved` keeps the name `FitError` uses.
- What the error claim covers (the plan's Decision): the error is measured at three samples in every span (fractions 0.25, 0.5, 0.75) against the placement by P4-16's frames, as the largest distance between a column of the loft's control net and the placed control point. For a sample, every point of the placed profile is within that distance of the surface point at the same `(u, v)` (both are one convex combination of the control points' columns, a rigid placement keeping weights and knots); between samples it is not proved. Rejected (plan): claiming a bound between samples. Rejected (the author's own): sampling the profile in `u`, which is unproved across `u` too and costs more.
- `SweepLimits` has no `Default`: the tolerance has none (PR #87) and a made-up one would be a silent promise. This departs from the usual "`Default` plus setters" rule for option structs; `#[non_exhaustive]` plus `new(required)` plus `with_` setters grows the same way (`SectionChange::new` is the precedent). `new` sets no limit on added sections; that default is the author's own and a stall always stops the loop. Rejected: a `Default` with a fixed tolerance; public fields as a literal (blocks growth); the tolerance as its own argument of `sweep` (the panel's rival; it would keep `Default` at the cost of a sixth argument).
- The sections' `v` is their path parameter, `(t_k - t_0) / (t_last - t_0)`, given to the loft (`loft_at`, crate-private), not the loft's own centripetal `v`. The placement is a smooth function of `t`, so the loft converges as the interpolant does and `v(t)` is known for the error. Rejected: centripetal `v`, under which the `v` of a point between sections is unknown and the measured error would carry a parameter mismatch (the author's own reasoning).
- The profile is given in place at the path's start (its coordinates in the start frame are kept); the first section is the profile bit for bit. Rejected: a profile in its own frame at the origin, which needs a placement argument (the author's own).
- Loop: one section per pass, at the midpoint of the worst span; stops: `<=` the tolerance passes, the budget (`Budget`), the error not halving within as many additions as there were sections when it last halved, a midpoint not strictly between its ends, or a section under the linear tolerance from a neighbour (all `Stalled`). Rejected (the author's own): splitting every span over the tolerance at once (the budget would count in batches); task 32's structural stall alone, which at the rounding floor takes on the order of path length over linear tolerance sections.
- `Sweep`, `SweepLimits` and `SweepStop` are `#[non_exhaustive]`. A missed tolerance is an error, not an `Ok` with a flag (design.md). Rejected: `achieved_error` for `achieved` (the panel's rename; `FitError` uses the bare name), `max_error` (reads as a bound), `path_parameters` (the sections' parameters on the path are the plan's word for them).
Revisit: the loop is O(n^2) in the sections (each pass refits and re-measures all of them); batching in `crates/construct/src/sweep.rs`, no public change. Revisit (names): `sweep` and the variant names are provisional until the sweep is used by a body operation (P4-25).

## PR #249 — 2026-12-14
M1 part 1: the area of a face, shell and body, `Body::face_area`, `shell_area` and `area`, each `-> Result<Measure, MeasureError>`, with `Measure` (`value()`, `error()`), `MeasureOptions` (`Default`, `with_error`, `with_max_points`) and `MeasureError`, all `#[non_exhaustive]`. The names, and the options and error shapes, are provisional: the plan names none.
- **Decision (plan): integrals on the exact shapes.** Rejected: summing over a mesh, whose error is the mesh's and which needs phase 7.
- **Decision (plan): in `topology`,** so `validate_geometry` can use it. Rejected: `kernel`, which S9 could not reach.
- Green's theorem along the loops: `F(u, v)` is the integral of `|S_u x S_v|` along `u` from the loop's first point, integrated against `dv` round the loop. A side collapsed to a pole or apex is at constant `v` in this crate's surfaces, so it contributes nothing and needs no special case. Rejected, the author's own: a tensor rule over the trimmed region, which needs the region trimmed; a separate rule for markers.
- Error: Gauss-Legendre with 4, 8, 16, ... points per piece; the error is the change from the previous count plus a rounding bound of `(2n + 32) * 2^-53` times the sum of the terms' magnitudes; the first count with error `<=` the target is returned. Rejected, the author's own: adaptive subdivision per piece (more code, same guarantee); a rigorous derivative bound (docs/enhancements.md).
- The area is positive for a face whose loops wind as its sense says. Rejected: taking the absolute value, which hides a face turned the wrong way.
- A shell's or body's target error is shared equally between its faces, so the sum meets it. Rejected, the author's own: summing then comparing, which lets one face's estimate hide behind another's.
- `MeasureError` is its own type, not `TopologyError`: it carries a `GeometryError`, which is not `Eq`, and the best measure.
Revisit: the default target of `1e-6` mm2 is absolute, so a large body needs `with_error`; a relative target is a new setter. Revisit (names): `Measure`, `MeasureOptions`, `MeasureError` and the three method names follow the plan's "volume and area"; volume (part 2) shares them.
- Name panel (GP confirmed the names, 2026-12-14): `MeasureError::NonFinite`, not `NotFinite`, after the repo's `NonFinitePoint` and `NonFiniteBoundingBox`. `Measure::error()` is the achieved error and `MeasureOptions::error()` the target. Rejected, the author's own: new `TopologyError` variants for measuring (it is `Eq` and cannot carry a `GeometryError` or the best measure). `error_bound` and `with_absolute_error`, from the research review, are unverified memory of other libraries and were not adopted.

## PR #252 — 2026-12-14

G4, first part: closed-form p-curves on planes and cylinders, in `geometry`.
- **Decision (G4): in `geometry`.** One public function, `closed_form_pcurve(curve, surface, tolerance) -> Option<Arc<dyn Curve2 + Send + Sync>>`, which finds the shapes through `as_any`. Rejected (plan): leaving it in `step` and writing it again for booleans. This part adds the plane and cylinder rows; STEP import still uses its own copy until the next part moves it, with golden files unchanged.
- **One public name** (owner, 2026-12-14). The result enum, the error, the grid constant and its rounding function stay private. Rejected (owner): four more public names, `ClosedFormPcurve`, `PcurveError`, `ANGLE_GRID` and `on_angle_grid`. So the result is the trait object topology already stores, read by downcasting through `Curve2::as_any`, and "no answer" is `None` for every reason: outside the table, exactly square to the surface, or refused by the p-curve's constructor. Rejected (author's own): a `Result` with a new `GeometryError` variant, which is a breaking change since that enum is not non-exhaustive; and `Box<dyn Curve2>`, which every caller in topology would turn into an `Arc`.
  Revisit: when a caller needs the reason; add a second function with a public error rather than change this one (enhancements.md). Changing this signature breaks callers.
- **The seam rule that moves is the angle grid** of PR #92 (2^-47 rad): a circle's p-curve on a cylinder starts on it, so a closed circle spans exactly `TAU`. The walk that moves p-curves by whole turns stays in STEP import (`cylinder_domain`, `fit_turn`), as PR #3 and G8 have it. Rejected (author's own): moving the walk too, which needs a face and its loops, not one curve and one surface.
- The arithmetic is step's, operation for operation, so the next part can switch import to it without changing a bit: exact-zero tests for "square to the surface", not the angular tolerance; a ruling's angle in `(-π, π]` with negative zero made zero; the curve's distance from the surface and the surface's domains not read. Rejected (author's own): the angular tolerance for "square", which would change which imports fail and how.
  Revisit: if a caller other than import needs curves off the surface refused; check the distance in `crates/geometry/src/pcurve.rs`, cheap to add.
- New row: an ellipse on a plane gives an `Ellipse2` from its projected axes scaled by its radii, an `Ellipse2` even with equal radii. An ellipse on a cylinder gives `None` (a sinusoid, fitted by S7).
- The grid's rounding at half a step, and the facts the cylinder row relies on (a turn is a whole number of steps, sums under 32 rad are exact), are tested inline, since the grid is private; its effect is tested through the public function, with a cylinder whose `u` domain is exactly the turn.

## PR #251 — 2026-12-14

X2 units. Lengths are scaled to millimetres once, as read: an SI metre with any prefix from exa to atto (written `DECA`, the SI spelling, not `DEKA`), or a unit converted from one by the factor the file gives (name not read). Scale is stored as multiply and divide, one of them 1, so a power of ten rounds once and a file in mm keeps every bit (including -0.0). Rejected: scaling by a single `f64` factor (1e-3 is not exact, so a mm file would change); reading units from the first representation only (author's own: a body in two representations with different units is ambiguous, so it is refused). A context listed once per representation is read once, so import time stays bounded by the file's size.
The plane angle unit (SI radian with a prefix, or a conversion-based degree) is read and checked but not used: no entity read today holds an angle; G9 is first. A context with no angle unit is accepted. Several length or several angle units, an unknown prefix, a converted unit based on another converted one, or a context-dependent unit is refused by name. The measure name `PLANE_ANGLE_MEASURE` is inferred from `LENGTH_MEASURE` (author's own inference; no source opened). Sources: NIST STEP File Analyzer entity list for the attribute meanings (public, names only); SI Brochure (CC BY 4.0) for prefixes.
Rejected (author's own): reporting the units on `ImportedBody` as a new public field `units`/`FileUnits`. It is not in the plan and removing it later would break callers, so it is left out.
Revisit: expose the file's units if a caller needs them; add `FileUnits` as `#[non_exhaustive]` and a field on `ImportedBody` (a breaking change to that struct, so it needs the owner).

## PR #253 — 2026-12-14
B7: the sheet has one side, and export refuses a solid with no volume. `square_sheet` is the unit square as one face of kind `Sheet`, built with the Euler operators and `remove_face`; the two-sided body keeps its builder as `two_sided_square` (the name is the author's own), with its JSON and `.stp` kept so earlier files still load. `is_sheet` and `can_enclose_alone` are gone: the body's kind picks the model, and the free halfedges pick the shell. A solid whose faces are all planes within the file's length uncertainty of the first, with parallel or antiparallel normals, is refused with the new `ExportError::SolidWithoutVolume` (a unit variant; GP approved the name and the shape, 2026-12-14), and `ExportError` is now `#[non_exhaustive]`, so this is the last breaking change to it. The test is `distance < uncertainty` (strict, as `Tolerance::is_zero`): a gap equal to the uncertainty is two planes. It runs after the faces are written, so a body with an unsupported curve gets that error first.
Rejected, the author's own (no source gives them): `NoVolume`, `FlatSolid`, `PlanarSolid`, `ZeroVolume` for the name; a struct-like variant (it cannot be built in `step`'s external tests, and nothing is worth carrying); one variant for both a flat solid and an open one; refusing a solid on one cylinder as well (B7's text says plane, and a cylinder with caps is a real solid); a thickness threshold for thin slabs (the rule is coplanarity, since the sides of a slab are not on its plane); `OpenSolid` (a later PR, if wanted).
Revisit: a different coplanarity test, such as the body's own tolerance and not the file's uncertainty; `on_one_plane` in `crates/step/src/shapes.rs`, one function, no API change. The variant's name could still be renamed before the release into `main` (the release PR lists it).
