# Topology

The half-edge structure, arenas and stable IDs, the Euler operators, and face sense.

**Status: first draft.**

Code: `crates/topology/src/`. The crate depends on `geometry` and `numeric` and
never names a concrete curve or surface.

## Half-edges, loops, faces, shells

Design.md calls the structure a doubly-connected edge list extended to 3D, and
chose half-edge over radial-edge on the assumption that early phases hold
manifold solids only; radial-edge is the migration path if non-manifold sheet
bodies are ever needed. A `Body` (`body.rs`) is six stores, one per entity
type. The types are in `entities.rs`:

| Entity | Holds |
|---|---|
| `Vertex` | a `Point3` position and `outgoing`, one halfedge starting here, `None` only for a vertex with no edges |
| `HalfEdge` | `origin`, `twin`, `next`, `prev`, `edge`, `parent_loop`, and its own `pcurve` |
| `Edge` | one `halfedge` (the one running along its curve) and the shared 3D `curve` |
| `Loop` | its `face` and a `LoopBoundary`: `Vertex(v)` for a lone vertex, or `HalfEdges(h)` for the cycle containing `h` |
| `Face` | `shell`, an `outer` loop, `inner` loops (holes), a shared `surface`, and `same_sense` |
| `Shell` | its `faces` |

How the pieces fit:

- A halfedge starts at `origin` and ends at its twin's origin. Its twin is
  the other side of the same edge and runs the opposite way. Halfedges of one
  loop are linked by `next` and `prev`.
- An `Edge` is a distinct arena type that holds the 3D curve, and its
  `halfedge` is the one running the way the curve's parameter increases. The
  decision and what it rejected (folding the edge into `twin`, a separate
  direction flag) are decisions.md, PR #8.
- P-curves live on the halfedge, as the path in the (u, v) space of that
  halfedge's face, and share the edge curve's parameter, so both halfedges'
  p-curves run the way the edge's curve runs, not necessarily the way the
  halfedge does (decisions.md, PR #8 and PR #11). They are per halfedge,
  rather than per edge, because on a seam both halfedges are on one face.
- A loop is either a lone vertex or a cycle of halfedges. The lone vertex is
  what the first operator makes, and a hole can shrink to a point
  (decisions.md, PR #8).
- Seams are explicit, as OpenCascade does it: a full cylinder has an ordinary
  closed `u` domain, a face that goes all the way round has a seam edge used
  once from each side, and parameters never wrap. Rejected: avoiding seams,
  as ACIS does (decisions.md, PR #4; the same entry's prior-art statement of
  what the two kernels do is from public documentation, not code). The test
  `crates/topology/tests/cylinder.rs` builds a cylinder with a seam.
- Curves and surfaces are `Arc<dyn ... + Send + Sync>`, because a split leaves
  two faces on one surface and a body should be usable from several threads
  (decisions.md, PR #8).

Entity fields are crate-private. Other crates read through accessors
(`halfedge.twin()`, `loop.boundary()`, `face.inner_loops()`), and only the
Euler operators write links.

## Arenas and stable IDs

Half-edge structure is cyclic and cannot be built from Rust references or
`Box`, so every entity lives in an arena, and entities refer to each other by
handle. Design.md separates two identity concerns that are easy to conflate.

**Handles are for traversal.** `Arena<T>` (`arena.rs`) is a `Vec` of slots
with a free list. A `Handle<T>` (`handle.rs`) is an index plus a non-zero
32-bit generation. Removing an entity pushes the slot onto the free list with
the next generation, so a handle to a removed entity fails with
`TopologyError::StaleHandle` instead of reaching the slot's next occupant.
This is the generational-index technique the `slotmap` crate packages;
design.md names the crate, and decisions.md, PR #8 records that the arena is
written in-house instead, in a small amount of code with no `unsafe`. Edge
cases decided there:

- A slot whose generation runs out is retired, not wrapped, so old handles
  never become valid again.
- Running out of 32-bit indices is `ArenaFull` from `insert`.
- A handle does not record its arena, so using one on another body is not
  detected (an arena ID in each handle was rejected).
- `Handle<T>` is typed, so a face handle will not compile where a vertex
  handle is wanted (the `compile_fail` example in `handle.rs`).

Handles may change across any operation that rebuilds topology.

**Stable IDs are for persistence.** `StableId` (`stable_id.rs`) is a
non-zero `u64`, assigned when an entity is created, never reused and never
renumbered, even after the entity is removed. `Entities<T>` (`store.rs`) wraps
an arena and keeps the two-way mapping, `id(handle)` and `handle(id)`, with
IDs stored beside the entities, not in them (decisions.md, PR #12).

- All bodies of one model share one `IdSource`, passed to `Body::new`. Clones
  share one atomic counter, so entities can later move between bodies and
  keep their IDs. A source that runs out gives `IdsExhausted` rather than
  start again.
- One untyped ID covers every kind of entity.
- `IdSource::last` and `StableId::new` exist so that import and loading can
  restore IDs.

The feature tree and STEP export reference stable IDs, not handles: downstream
code that must remember geometry across a rebuild holds an ID (design.md,
Storage and identity). STEP export writes them in entity names as `rcad:<n>`
(decisions.md, PR #81; [chapter 09](09-step.md)).

## Euler operators and the Euler-Poincare invariant

Topology is not built by hand-wiring handles. Construction goes through
Euler operators, after Mäntylä's *An Introduction to Solid Modeling* (1988)
[1], which design.md names as the canonical reference. In `euler.rs`:

| Operator | Method | Inverse |
|---|---|---|
| MVFS | `make_vertex_face_shell`: a shell of one face bounded by one vertex | KVFS `kill_vertex_face_shell` |
| MEV | `make_edge_vertex`: an edge from a corner to a new vertex | KEV `kill_edge_vertex` |
| MEF | `make_edge_face`: a new edge that splits a face in two | KEF `kill_edge_face` |
| KEMH | `kill_edge_make_hole`: a bridge edge becomes a hole | MEKH `make_edge_kill_hole` |

The invariant they keep is the Euler-Poincare formula, written in design.md as

    V - E + F - (L - F) - 2(S - G) = 0

with `V`, `E`, `F`, `L`, `S` the vertex, edge, face, loop and shell counts and
`G` the number of handles (holes through the solid). The module doc says each
operator keeps it true, has an inverse, and either succeeds or leaves the body
as it was. Each operator's effect on the counts is the textbook one; for
instance MEV adds one vertex and one edge, and MEF adds one edge and one face.
I checked the code for the way each operator moves links, not each operator's
counts against the formula; the formula is enforced independently by
`validate()` ([chapter 05](05-validation.md)).

Points that matter when using or changing them:

- **Corners.** An edge is attached at a `Corner`: `LoneVertex(loop)`, or
  `Before(halfedge)` for the start of that halfedge. Naming only the vertex is
  ambiguous once it has two edges (decisions.md, PR #14).
- **MEV is not Mäntylä's general form.** It only adds a new vertex at the
  end of the edge; the splitting form was rejected because it moves ends of
  edges whose curves are already fixed (PR #14).
- **MEF returns the halfedge on the new face**, so the order of its corners
  decides which side is new. A split can put the new face on another surface
  if given a p-curve for each halfedge that moves (`FaceGeometry`). The new
  face takes the old face's `same_sense`. Holes stay with the old face
  (PR #21).
- **KEMH makes a hole of the part its halfedge runs to**; deciding which part
  is inside needs geometry, so the caller chooses. Moving a hole to another
  face is done by joining it to a loop (MEKH), splitting, and cutting it free
  (PR #22).
- **No operator changes the genus**, so a hole through a solid cannot be built
  yet; Mäntylä's KFMRH was left out (PR #22).
- **Operators check structure, not geometry.** They do not check that a curve
  or p-curve meets its vertices; the caller supplies an `EdgeGeometry` and
  `validate()` does not check this yet either (decisions.md, PR #14 and its
  edit).
- **Atomicity.** A failure partway removes what was added (PR #14). The tests
  `running_out_of_ids_partway_changes_nothing` and its siblings, inline in
  `euler.rs` because the public API cannot exhaust IDs, check it.
- **Position check.** A non-finite position is refused before anything is
  inserted (PR #28).
- Direct handle manipulation outside these operators is a bug, not an
  optimization (design.md).

`validate()` is defence in depth, not the primary safety mechanism: operators
stop structural corruption, exact predicates stop numerical misclassification.

## Face sense

Design.md's convention: face normals point outward from solid material. A
face's outward normal is its surface's normal `S_u x S_v`, reversed when the
face's `same_sense` is `false`. Outer loops wind counter-clockwise viewed from
outside; holes clockwise.

- `Face::same_sense()` reports it. A new face starts `true`, a face made by
  `make_edge_face` takes the sense of the face it split, and
  `Body::set_face_sense(face, bool)` changes it.
- Setting the sense does not rewind the loops. `validate()` reports a face
  whose loops and sense disagree with `Fault::WrongLoopWinding`
  ([chapter 05](05-validation.md)).
- The flag maps one to one to STEP's `same_sense` on `ADVANCED_FACE`. It was
  the owner's choice over requiring every surface normal to point out of the
  solid, which would need an inward variant of every shape under a hole's wall
  and reversed surface copies on import (decisions.md, PR #71 and PR #72).
- Reversing a face is a flag flip. A two-sided sheet has one face with `true`
  and its back with `false` (usage.md, Building a body;
  `crates/topology/tests/winding.rs`).

## Records: saving and loading bodies

`record.rs`. `Body::record()` produces a `BodyRecord`: for each entity kind a
list in order of ID, with every link written as a `StableId` and each curve and
surface as a geometry record (`CurveRecord`, `Curve2Record`,
`SurfaceRecord` from `geometry`). It also saves `last_id`, the source's last ID.
`record()` fails with `NoGeometryRecord` if a shape has no record.

`Body::from_record(&record, ids, tolerance)` loads in two passes. First every
entity, with its geometry rebuilt through its constructor at `tolerance` and
its links set to a placeholder handle. Then the links, looked up by ID. Then
`validate_structure`. Duplicate IDs and links to unknown IDs are
`LoadError::DuplicateId` and `UnknownId`. The supplied `IdSource` is advanced
past `last_id` so that an ID removed before saving is never given out again.

Reasons and rejected alternatives: decisions.md, PR #34 (saving handles was
rejected as they are not stable across a rebuild; replaying operators was
rejected as the body keeps no history) and PR #33 (records hold constructor
inputs, so normalised shapes come back equal within tolerance, not bit for
bit; `serde` is optional). `FaceRecord::same_sense` is left out of JSON when
`true` and read as `true` when absent, so JSON from before faces had a sense
still loads (`#[serde(default, skip_serializing_if)]`).

`from_record` uses `validate_structure`, not `validate`, so a loaded body is
not checked for winding; enhancements.md, Checking loaded records in full,
lists this limit. The JSON is a debug and test format with no stability
promise (design.md, Serialization).

Tests: `crates/topology/tests/records.rs`, `stable_ids.rs`, `arena.rs`,
`euler.rs`, `box.rs`, `cylinder.rs`, and the byte-for-byte golden JSON in
`examples.rs` (decisions.md, PR #45).

## Known limits

From enhancements.md: every edge has two halfedges and each belongs to a face,
so a surface with a real boundary edge cannot be stored; open surfaces are
two-sided sheets (Topology, Open boundaries and open meshes). Whether a shell
is open or closed is therefore not recorded anywhere; STEP export guesses it
from the surfaces (PR #81).

## References

1. M. Mäntylä, *An Introduction to Solid Modeling*, Computer Science Press,
   1988. Named in design.md as the canonical reference for halfedge
   structure, Euler operators and the Euler-Poincare formula. Not opened for
   this chapter; I cite it for the operators' names and the formula as
   design.md gives them, and nothing in this chapter depends on a page of it
   (source to confirm for any detail beyond that).
2. docs/design.md, Topology representation, Topology construction and Storage
   and identity; docs/decisions.md, PR #4, #8, #11, #12, #14, #21, #22, #26,
   #28, #33, #34, #45, #71, #72, #81. Read in full.
