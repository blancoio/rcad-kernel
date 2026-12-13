# Kernel Design

## Scope

A from-scratch B-rep CAD kernel in Rust. Priorities, in order: correctness,
then extensibility toward feature-history preservation, then performance.

## Non-goals

Explicitly out of scope, so work doesn't drift into them:

- Sketcher, constraint solver, or 2D geometric constraint handling
- Mesh-based (polygon-soup) modeling — this is an exact B-rep kernel
- Assemblies and assembly-level structure
- Mesh repair, healing, or import of dirty geometry
- Direct/synchronous modeling (push-pull on imported bodies)
- Any UI, app shell, or rendering beyond producing tessellation output
- File formats other than STEP AP242 and the debug JSON, both below. No
  IGES, AP203 or AP214, and no mesh formats on import

Free-form surfacing (NURBS, lofts, G2 continuity) *is* in scope — later
phase, not out of scope. See NURBS and free-form surfaces below.

## Phasing

- **Phase 1 — scaffolding, primitives, structure.** Workspace layout, arena
  storage, geometry primitives, halfedge topology, Euler operators, basic
  solid construction, JSON round-trip for test shapes. Invariant checks use
  tolerance-based `f64` comparisons as a known-temporary placeholder.
- **Phase 2 — exact arithmetic.** Make the decisions that build topology
  exact: which side of a line or plane a point lies on, and whether two
  vertices coincide. Both are computed from coordinates with adaptive-precision
  arithmetic (Shewchuk). Comparisons that model geometry within a tolerance
  stay `f64`: whether an extent is zero, whether axes are parallel, whether an
  angular range exceeds a turn. No change to the topology structure's shape.
  Callers of the exact decisions change, because an exact answer needs the
  coordinates, not a value already rounded from them.
- **Phase 3 — NURBS and fitting**, decomposed in [plan.md](plan.md).
- **Phase 4+ — construction operations, booleans, feature tree,
  tessellation/rendering.** Not decomposed yet. Boolean ops depend on
  phase 2; the feature tree can likely start in parallel.

This split exists so "is the structure right" and "is the structure exact"
are reviewed as separate efforts, rather than one task trying to be both.

## Conventions

Fixed early because they're expensive to change and cheap to state.

- **Units.** Model space is millimetres. `1.0` means 1 mm. Millimetres
  rather than Parasolid's native metres because STEP files and mechanical
  CAD are mm-native; the unit choice matters far less than the
  tolerance-to-size ratio below.
- **Orientation.** Face normals point *outward* from solid material. A
  face's outward normal is its surface's normal, reversed when the face's
  `same_sense` flag is false. Outer loops wind counter-clockwise viewed from
  outside the solid; inner loops (holes) wind clockwise.
- **Handedness.** Right-handed coordinate system throughout.
- **Parameter domains.** Curves and surfaces expose their own parameter
  ranges rather than assuming normalized `[0,1]`; normalization happens at
  call sites that need it.

## Tolerance model

Defaults are chosen to match Parasolid's published precision conventions.
For geometry produced to them, being *tighter* than the source kernel is
actively harmful: a gap well within
Parasolid's tolerance reads as a real gap here, turning valid bodies into
leaky ones. These are published conventions from Parasolid's documentation,
not licensed technology.

**Tier 1 — kernel precision.** Two points are coincident below `1e-5` mm
(Parasolid's `1e-8` at metre base unit). Directions are parallel below
`1e-11` radians.

**Tier 2 — local/tolerant precision.** Individual edges and vertices may
carry a *looser* precision than the session value, for geometry imported
from dirty sources. This is how tolerant modeling works in Parasolid and
ACIS. Not implemented in phase 1, but `Tolerance` must be shaped as a
per-entity value from the start, not a global constant, or this cannot be
added later without touching everything.

**Tier 3 — tessellation/chord tolerance.** Typically `0.001`–`0.1` mm,
controls triangle density for display and CAM. A completely separate
concern from modeling tolerance and must not share a type with it.

**Import tolerance** is looser still — incoming files are dirtier than the
kernel that wrote them. OpenCascade's STEP reader defaults to `1e-4` mm for
exactly this reason, a thousand times looser than its internal confusion
value. Strict internally, forgiving at the door.

### Dynamic range

The tolerance-to-model-size ratio is the real constraint, not the absolute
number. Parasolid pairs `1e-8` precision with a `1000`-unit size box for a
ratio of `1e11`. At mm base units, `1e-5` mm precision gives a maximum
model extent of ~1 km — ample for anything in scope.

Tolerance is therefore a **per-model configurable value with a documented
dynamic range**, not a hardcoded constant. `f64` carries ~15-16 significant
digits; a `1e11` ratio leaves four digits of guard band, and that budget
must be respected rather than assumed.

### Validity rules that follow

- **Transitivity.** Linear precision must be transitive. If A and B are
  coincident, and B and C are coincident, but A and C are not, the body is
  invalid. This is a concrete `validate()` check and a non-obvious one.
- **100x guard band.** Geometry not *intended* to be coincident should be
  separated by more than 100x linear precision (and 100x angular for
  parallelism). Raw precision is a floor to stay away from, not a target to
  design against.

## Storage and identity

Two different identity concerns, easy to conflate and important not to:

- **Arena storage with generational indices.** Halfedge structures are
  cyclic and cannot be expressed with Rust references or `Box`. All
  topology entities live in arenas (one per entity type), referenced by
  generational index (`slotmap`-style: index + generation counter, so a
  stale handle to a freed slot fails rather than silently aliasing a new
  entity). These handles are *internal* and may change across any
  operation that rebuilds topology.
- **Stable IDs for feature history.** Separately, every entity carries a
  persistent ID assigned at creation, never reused and never renumbered.
  These survive rebuilds and are what the feature tree and any STEP export
  reference. Arena handles are for traversal; stable IDs are for
  persistence.

The mapping between the two is maintained by the kernel. Downstream code
that needs to remember geometry across a rebuild must hold a stable ID,
never an arena handle. This distinction is a phase 1 decision because
retrofitting stable IDs onto a structure that only has arena handles means
touching every operation.

## Topology representation

Standard DCEL (doubly-connected edge list), extended to 3D with faces
carrying surface references:

- **Vertex** — position (a `geometry` point), one outgoing halfedge handle,
  or none for a vertex with no edges yet
- **HalfEdge** — origin vertex, twin, next/prev within its loop, parent
  loop, and a **p-curve**: the halfedge's path in the (u,v) parameter space
  of its face's surface
- **Edge** — the twin pair; 3D curve geometry attaches here. Whether this is
  a distinct arena type or folded into `HalfEdge.twin` is an explicit task-6
  decision, not a default — it determines where curve geometry lives
- **Loop** — boundary of a face (one outer loop, zero or more inner loops):
  an ordered cycle of halfedges, or a lone vertex with no edges. The lone
  vertex is what MVFS creates, and a hole can shrink to one point
- **Face** — its loops plus a reference to its underlying `Surface`
- **Shell** — closed set of faces forming one connected solid boundary

**P-curves are not optional.** A trimmed surface needs its boundary
represented in the surface's own parameter space, not only in 3D. OpenCascade
calls these p-curves or curves-on-surface; Parasolid calls them SP-curves and
attaches them to edge fins. The 3D curve and its p-curve must stay consistent
within tolerance. This is a phase 1 structural decision because retrofitting
it touches every topology operation.

Halfedge chosen over radial-edge on the assumption that early phases are
manifold-solid-only. Radial-edge is the migration path if non-manifold
sheet bodies become a requirement; these types should be shaped so that
migration doesn't force a rewrite of everything downstream.

## Topology construction — Euler operators

Topology is **not** built by hand-wiring handles. All construction and
modification goes through Euler operators (Mäntylä's MVFS, MEV, MEF, KEMH,
and their inverses), which maintain the Euler-Poincaré invariant by
construction:

    V - E + F - (L - F) - 2(S - G) = 0

This is how production kernels guarantee a solid can't be driven
non-manifold by a malformed sequence of edits, and it matters more for
"rock-solid from the start" than exact predicates do — predicates stop
*numerical* misclassification, Euler operators stop *structural*
corruption. Direct handle manipulation outside these operators is a bug,
not an optimization.

`validate()` is then a defence-in-depth check (Euler formula holds, every
twin is reciprocal, every loop closes, winding is consistent, no dangling
handles), not the primary safety mechanism.

## Numeric foundations

Two different notions of "exact" apply, and they must not be conflated:

- **Topological predicates** — orientation tests (`orient2d`, `orient3d`):
  which side of a line/plane a point falls on. These are exactly decidable
  with adaptive-precision arithmetic. Phase 1 computes their sign in plain
  `f64`; phase 2 makes it exact with Shewchuk's algorithms, the same technique
  used inside Parasolid/ACIS/OpenCascade. Whether through the `robust` crate
  or our own implementation from the paper is decided in phase 2.
  (`incircle`/`insphere` are Delaunay predicates — they belong to
  tessellation, not B-rep classification.) After phase 2, no `f64`
  comparison decides topology:
  - orientation and vertex coincidence are exact;
  - every other comparison is listed in decisions.md as tolerant modeling,
    with its reason.
- **Vertex coincidence** — whether two points are closer than the linear
  tolerance. This is a distance against a tolerance, not a sign, but it can
  still be decided exactly from the coordinates: the sum of squared
  differences against the tolerance squared, without rounding. It stays
  non-transitive, so `validate()` keeps checking transitivity.
- **Curve/surface intersections** — not exactly solvable in general;
  they're transcendental. These use tolerant modeling: every geometric
  entity carries an explicit tolerance, and topology is built to be
  numerically consistent *within* that tolerance, never via scattered
  ad-hoc epsilons. True coincidence ties (a point exactly on a line, past
  what tolerance resolves) are where Simulation of Simplicity — consistent
  symbolic perturbation — applies; not needed until intersection-curve
  construction, noted so it isn't rediscovered from scratch.

`Tolerance` is introduced in phase 1 and threaded through from the start. Its
helpers take values already computed in `f64` (a length, an angle). They stay
as they are, for tolerant modeling. The exact decisions are separate functions
in `numeric` that take coordinates, so their callers change in phase 2.
Rejected: making `Tolerance` the only seam, which cannot be exact, because
rounding has already happened before its helpers see the value.

## Geometry layer

`Curve` and `Surface` traits, structurally separate from topology so
topology never depends on a concrete curve/surface implementation.

**Dual representation.** Analytic surfaces (`Plane`, `Cylinder`, `Sphere`,
`Cone`, `Torus`) stay distinct types *alongside* NURBS rather than being
converted to NURBS. This is what every major kernel does: analytic-analytic
intersections have closed-form exact solutions (plane ∩ cylinder = an
ellipse, exactly), while NURBS ∩ NURBS requires iterative numerical
marching. Converting a plane into a NURBS patch discards exactness for
nothing.

**Derivatives to order 2, minimum.** The trait exposes
`derivatives(u, v, order)`, not just `evaluate()` and `normal()`.
High-quality free-form surfaces require G2 (curvature) continuity, not just
G1 (tangent). Designing the trait with only first derivatives means
rewriting it later.

**Degenerate boundaries** are a first-class case, not an exotic one. A cone
apex, a sphere pole, and a sharp edge on a lofted surface all collapse a
surface boundary to a line or point, leaving the normal undefined there.
Degenerate edges carry an explicit flag rather than being discovered by
numerical accident. How a collapsed boundary is represented in topology is
still open (drafts/phase-3.md, Q2) and is decided before phase 4 needs it. When
the normal there counts as undefined is phase 3's shared rule, below.

Phase 1 implementors: `Line`, `Plane`, `Circle`/`Arc`, `Cylinder`. The
curved pair is deliberate — a line/plane-only phase 1 can only build boxes,
which under-tests the trait boundary. A cylinder (planar caps, one curved
lateral face, circular edges, a seam) is the smallest shape that exercises
the whole stack.

## NURBS and free-form surfaces

Later phase, but the requirements are recorded now because they constrain
the trait design above.

Phase 3 is decomposed into tasks 21-33 in [plan.md](plan.md), from the
planning brief [drafts/phase-3.md](drafts/phase-3.md) and the research behind
it. Where the brief differs from this document, this document holds.

Target validation case: **lofted free-form surfaces through spline
sections.** They stress several things at once — dense point-set input, G2
continuity requirements, high-curvature regions, and a sharp or near-cusp
edge that is a degenerate boundary.

Required machinery:

- Rational B-spline curves and surfaces up to degree 25, the limit
  OpenCascade also uses; knot vectors and knot insertion. Degree elevation
  arrives in phase 4, with lofts: fitting takes its degree from the caller,
  so only making loft sections compatible needs it
- de Boor evaluation (numerically stable) for points. Fitting needs the
  basis-function values themselves, so those are computed too, but never
  used to evaluate a point
- **Fitting and approximation** — interpolation and least-squares fitting of
  a spline through point data to a specified tolerance. This is a separate
  concern from evaluation and gets its own crate: evaluation answers "given
  a curve, where is it"; fitting answers "given points, what curve". ACIS
  keeps a distinct `SPAresfit` tolerance for precisely this reason
- **Construction operations** — loft/skin through sections, sweep, ruled
  surfaces. A loft passes a surface through sections, so these are
  surface-producing operations, not primitives

Choices for phase 3. Each is expensive to reverse, because saved data or many
callers depend on it. The tasks that make them record the rejected
alternatives in decisions.md:

- **Storage.**
  - Control points and weights are kept as a pair, never pre-multiplied, so
    positions read back exactly.
  - Weights are strictly positive. A negative weight takes a curve outside its
    control points, and its bounding box is then wrong.
  - Knots are a flat list, compared exactly and never rescaled, because a
    p-curve shares its edge's parameter.
  - Ends are clamped only, and other forms are converted on input; parameters
    never wrap.
  - Trimming inserts knots rather than adding a separate domain.
- **2D and 3D.** Parameter-space and model-space splines are separate public
  types over one private core, so neither can pass for the other.
- **Derivatives.** Rational derivatives use the quotient-rule recurrence, up
  to the existing order cap of 16. They never vanish above the degree, so
  there is no degree-based cap.
- **Undefined normals.** One shared rule decides when a normal is undefined
  rather than poorly conditioned. It compares `|S_u × S_v|` with the largest
  `|S_u|` and `|S_v|` over the face, scaled by tolerance over model size.
  Rejected: an angle-based test, because at a sphere's pole `S_u` and `S_v`
  stay perpendicular while both shrink to zero.
- **Fitting.**
  - It has its own tolerance type.
  - Parameterization is the caller's choice, defaulting to centripetal.
  - The solver is a banded least-squares solve by Givens QR, with a rank
    check. Rejected: normal equations, which lose accuracy as the square of
    the condition number without saying so.
  - A tolerance that isn't met is an error, not a flag.
  - The maximum-error claim is exact at the data points, and a convex-hull
    bound between them.

## Error handling and FFI constraints

The kernel is cross-platform (iOS, macOS, Linux, Windows and others) and is
consumed over FFI, and panics cannot safely unwind across an FFI boundary.

- Fallible operations return `Result` with a typed kernel error. Euler
  operators, geometry evaluation outside a parameter domain, and
  `validate()` are all fallible.
- Panics are reserved for genuine internal invariant violations — bugs,
  not user input. They are never a control-flow mechanism.
- Kernel crates avoid dependencies that don't build on every target (iOS,
  macOS, Linux, Windows and other cross targets). `std` is fine; `no_std` is
  not a goal.
- No global mutable state, so multiple kernel instances can coexist in one
  process.

## Serialization

A `serde` JSON representation of topology + geometry, added in phase 1, so
test shapes can be built, diffed, and inspected without any rendering layer
or app shell. Curve and surface records live in the `records` crate (Crate
layout).

This is a **debug and test format, not a persistence format** — no
stability guarantee across versions, no migration path. Real persistence is
STEP, below. Keeping that explicit prevents the JSON
from accreting compatibility obligations it was never meant to carry.

## STEP (ISO 10303 AP242)

STEP is how bodies leave and enter the kernel. It lives in its own `step`
crate, over `geometry` and `topology`, so the core never depends on a file
format.

- **Target.** AP242 Edition 4, written as a Part 21 text file, using the
  ISO 10303-42 B-rep entities. Not AP203 or AP214. The exact schema name in
  the file header is taken from the standard when the writer is built, not
  from memory or another kernel's output.
- **Our own reader and writer.** Part 21 is a small grammar, and the kernel
  stays near-dependency-free. A STEP crate would also bring its whole
  generated schema, far more than the entities used here.
- **Export first.** Export reads finished bodies and changes nothing in the
  kernel, so it can start once phase 1 is done. Import needs more: valid
  geometry only, as the Non-goals say.

**Mapping.** One body is one `MANIFOLD_SOLID_BREP` when its shell is closed,
otherwise a `SHELL_BASED_SURFACE_MODEL` holding an `OPEN_SHELL`.

| Kernel | STEP |
|---|---|
| Vertex | `VERTEX_POINT` on a `CARTESIAN_POINT` |
| Edge and its 3D curve | `EDGE_CURVE` on a `LINE` or `CIRCLE` |
| HalfEdge | `ORIENTED_EDGE`, its orientation relative to the edge's curve |
| Loop of halfedges | `EDGE_LOOP` |
| Lone-vertex loop | `VERTEX_LOOP` |
| Outer and inner loops | `FACE_OUTER_BOUND` and `FACE_BOUND` |
| Face | `ADVANCED_FACE` on a `PLANE` or `CYLINDRICAL_SURFACE` |
| Shell | `CLOSED_SHELL` or `OPEN_SHELL` |

Around the body sit the product and context entities a reader needs to find
it: product, shape representation, millimetre and radian units, and an
uncertainty for lengths.

- **Face sense.** `ADVANCED_FACE`'s `same_sense` says whether the surface's
  normal points out of the solid. It maps one to one to the face's own
  `same_sense` flag, chosen in task 20 over requiring every surface normal to
  point out.
- **P-curves on export.** Left out. AP242 allows a B-rep without them, and
  most readers compute their own. Writing them, as `PCURVE` on a
  `SURFACE_CURVE`, is a later option if a reader needs them.
- **P-curves on import.** Every halfedge must have a p-curve (Topology
  representation). Files often lack them, so the importer computes them. On
  a plane or a cylinder they follow from the 3D curve in closed form. On a
  spline surface they must be fitted, which phase 5 plans for intersection
  curves anyway, and is why spline import waits for it.
- **Stable IDs.** Part 21 instance numbers (`#12`) are local to one file and
  are renumbered freely. Whether stable IDs also travel in the file, in each
  entity's name, is decided when export is built.
- **Import tolerance.** Imported geometry is checked against the import
  tolerance (Tolerance model), not kernel precision. Imported entities keep
  that looser value as their own per-entity tolerance (Tier 2), so a valid
  import is not rejected for gaps its source kernel accepted.
- **Rejection, not repair.** An entity the kernel can't represent, or a body
  that fails `validate()` at the import tolerance, is an error naming the
  entity and its instance number. Nothing is skipped silently and nothing is
  healed. Healing stays a non-goal.
- **Supported set grows with the geometry.** Import accepts what the
  geometry layer has: lines, circles, planes and cylinders now; B-spline
  curves and surfaces after phase 3, with fitted p-curves. Spheres, cones and
  tori wait until those surfaces exist, which needs the collapsed-boundary
  decision.

## Feature tree

Not implemented in phase 1, but its shape constrains phase 1, which is why
it's recorded here: a DAG of parametric operations, each referencing prior
geometry by stable ID (see Storage and identity), that regenerates the
B-rep on replay.

The hard, unsolved-in-general problem it eventually faces is **persistent
naming** — when a feature is edited and the model rebuilds, downstream
features must re-bind to the "same" face or edge even though the topology
was regenerated. Every commercial kernel has its own scheme and none is
fully robust. Stable IDs are the foundation for this, not the solution to
it. Flagged now so it's understood as a known-hard design problem when it
arrives, not a detail.

## Boolean operations

Target approach: **face-face intersection + reclassification**, as used by
Parasolid, ACIS, and OpenCascade. Compute intersection curves between face
pairs, split faces along them, classify each resulting face/edge/vertex as
in/out/on the other solid using exact predicates, keep what the requested
operation calls for.

Of the three common industry approaches — this, BSP-tree CSG, and
arrangement-based/Nef polyhedra — it's the only one that stays NURBS-native
rather than forcing early tessellation to polygons, which is required for
feature-history preservation.

The algorithm is **not user-customizable**, matching NX/SolidWorks/CATIA.
Boolean robustness comes from hardening one code path against edge cases
over years; a pluggable algorithm multiplies that surface for a
customization users don't want. The legitimate customization axis is
**tolerance** (how aggressively near-coincident geometry merges), exposed
later as a parameter.

Not implemented until phase 3+; recorded now so phase 1/2 types don't
foreclose it.

## Rendering boundary

The kernel exposes tessellation output (triangle meshes) only. No `wgpu`
types or GPU-specific data appear in `numeric`, `geometry`, or `topology`.
Deferred to phase 3+.

When picked up: WebGPU (and `wgpu`) has no hardware tessellation-shader
stage, so "GPU tessellation" means compute shaders, not a fixed-function
pipeline stage. Target is curvature-adaptive compute-shader patch
evaluation — denser sampling where a patch curves more. A fixed-density
compute grid, or CPU-side adaptive subdivision, are acceptable simpler
stand-ins for a first version.

## Crate layout

- `numeric` — `Tolerance` (per-entity, see Tolerance model), orientation
  predicates and exact coincidence (phase 1: `f64`; phase 2: exact)
- `geometry` — `Curve`/`Surface` traits; `Line`, `Plane`, `Circle`/`Arc`,
  `Cylinder`
- `nurbs` (phase 3) — B-spline/NURBS curves and surfaces, knot machinery;
  over `numeric` and `geometry`
- `records` — the saved form of every curve and surface: closed record enums,
  building shapes from records and records from shapes; over `geometry` and
  `nurbs`
- `topology` — arenas, halfedge structure with p-curves, Euler operators,
  `validate()`; saves bodies through `records`
- (later) `fit` — point-set interpolation and least-squares approximation
- (later) `kernel` — geometry + topology together, boolean ops, loft/sweep,
  feature tree
- (later) `tessellate` — B-rep → triangle mesh

**Records sit above the shapes.** Each record enum is closed: one variant per
shape the kernel can save, so saving and loading are checked exhaustively by
the compiler (PR #33). For `nurbs` to be a crate of its own, with its
boundary enforced by the compiler, the enums must live in a crate that sees
both it and `geometry`. That crate is `records`. A shape trait cannot return
its own record, since `geometry` cannot name types above it, so `records`
recognises a shape by downcasting: every shape trait has `as_any()`, and
`records` matches on the types it knows. A shape it does not know has no
record. Record tags are shape names, not Rust paths, so the JSON format does
not change with the move.

Rejected:
- NURBS as a module of `geometry`, which is cheaper today but keeps the
  boundary only by convention, and makes a later split move more;
- a `record()` method on each trait, which would need `geometry` to depend on
  the crate above it;
- a visitor trait, which is more code for the same effect as downcasting;
- the open registry PR #33 rejected, which finds shapes by name at run time.

`fit` stays its own crate: it only builds NURBS shapes, has no records, and
keeps its solver out of the core.
- `step` — AP242 Part 21 export and import, over `geometry` and `topology`

## Licensing

The kernel is open source under a permissive licence. Apache-2.0 (or
MIT/Apache-2.0 dual, the Rust ecosystem default) is the fit. Apache-2.0 also
carries an explicit patent grant.

If outside contributions ever arrive, a CLA keeps relicensing options open;
without one, the licence is effectively frozen by the contributor set.

## Testing strategy

- **Invariant-based.** Every Euler operator sequence ends with a
  `validate()` assertion in tests; Euler-Poincaré is checked numerically,
  not just structurally.
- **Round-trip.** Build → serialize → deserialize → `validate()` → compare,
  for every test shape.
- **Known-hard numeric cases.** Near-collinear and near-coplanar inputs are
  tested from phase 1, where they're expected to fail or be imprecise, so
  phase 2's exact predicates have a concrete regression target rather than
  being asserted to work in the abstract.
- **Property-based testing** for Euler operator sequences — random valid
  sequences should never produce an invalid solid. Done with a small seeded
  generator in the tests rather than `proptest`, so the kernel stays
  near-dependency-free; fixed seeds make every failure repeat. What this
  gives up is `proptest`'s shrinking to a minimal failing case.

## Open questions (deferred)

- Whether `Edge` is a distinct arena type or folded into `HalfEdge.twin`
  (task 6)
- Where p-curves are stored — on `HalfEdge` directly or in a side table
  keyed by (halfedge, face)
- Radial-edge migration trigger (see Topology representation)
- Persistent naming scheme for the feature tree (see Feature tree)
- Whether `Sphere`, `Cone`, `Torus` land before or after NURBS
- Tolerance customization surface for boolean ops

## References

Named for research and grounding, not as a substitute for the decisions
above. Search by name and standard number rather than relying on any one
archived link surviving; confirm what's current when actually looked up.

**How to use the kernel implementations listed here.** Read them for design
rationale — why an author chose a structure, what they found didn't work,
what an issue thread concluded. Record the reasoning in `docs/decisions.md`
in your own words, with attribution. Do not copy code, and do not paste
comments verbatim (a comment is authored prose, same as the code around it).
The ideas are free; the text is not.

- **ISO 10303-42** — STEP geometric and topological representation schema;
  the B-rep entity definitions AP242 files serialize
- **ISO 10303-242 (STEP AP242)** — latest published edition is Edition 4
  (2025); target this, not AP203/AP214/IGES
- **ISO 10303-21** — STEP physical file encoding (Part 21), relevant at
  export time
- **ASME Y14.5** / **ISO 1101** — GD&T semantics; relevant once semantic
  PMI matters
- **IEEE 754** — floating-point semantics underlying all `f64` use
- Mäntylä, *An Introduction to Solid Modeling* (1988) — canonical reference
  for halfedge/DCEL, Euler operators, and the Euler-Poincaré formula
- Shewchuk, *Adaptive Precision Floating-Point Arithmetic and Fast Robust
  Geometric Predicates* — the technique behind the `robust` crate
- `robust` crate (crates.io) — Rust port of Shewchuk's predicates
- `slotmap` crate (crates.io) — generational-index arena storage
- Edelsbrunner & Mücke, *Simulation of Simplicity* — symbolic perturbation
  for true-degenerate cases
- Weiler, radial-edge data structure papers — non-manifold topology,
  relevant if migrating off halfedge
- CGAL Nef polyhedra / arrangement-based booleans — the approach not
  chosen; useful for understanding the trade-off
- Parasolid functional description, "Session and Local Precision" — source
  of the tolerance model above (transitivity, guard band, size box,
  tolerant/local precision)
- Piegl & Tiller, *The NURBS Book* — knot vectors, de Boor, fitting and
  approximation algorithms
- `truck` (ricosjp/truck) — existing open-source Rust B-rep kernel with
  NURBS on wgpu. Not a dependency; read `truck-base` and `truck-topology`
  as a reference for how these decisions look in Rust
- `fornjot` (hannobraun/fornjot) — abandoned Rust B-rep kernel; the author's
  writeups on why mainline was dropped for experiments are worth reading for
  which structural choices didn't hold up
