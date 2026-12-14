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

