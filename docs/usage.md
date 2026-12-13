# Using the kernel

How to build and check a body with rcad as it stands. rcad is experimental and
its API will change. [STATUS.md](STATUS.md) says how far it
has got, and [design.md](design.md) says where it is going.

The Rust code below runs as a doctest of the `topology` crate, so `cargo test`
fails if this guide stops matching the API.

## The crates

| Crate | What it holds |
|---|---|
| `numeric` | `Tolerance`, the linear and angular tolerances every comparison uses, and the exact predicates `orient2d`, `orient3d` and `coincident`. |
| `geometry` | Points and vectors, and curves and surfaces behind the `Curve`, `Curve2` and `Surface` traits: `Line`, `Circle`, `Plane` and `Cylinder` in model space, and the p-curves `Line2` and `Circle2` in a surface's `(u, v)` space. |
| `topology` | `Body`, which owns the vertices, edges, loops, faces and shells, the Euler operators that change it, `validate()` and `validate_structure()`, and `BodyRecord` for saving and loading. |
| `step` | STEP Part 21 files: `Part21Writer`, the AP242 header and context, and `export_body`, which writes a body of planes, cylinders, lines and circles; `read`, which reads any Part 21 file into untyped instances, and `import_body`, which builds a body from one. See [Writing STEP](#writing-step) and [Reading STEP](#reading-step). |

Units are millimetres and radians. `Tolerance::default()` is 1e-5 mm and
1e-11 rad.

## Exact predicates

`orient2d`, `orient3d` and `coincident` decide from the `f64` values they are
given exactly, with no rounding error: a fast filter answers when it is
certain, and exact arithmetic answers otherwise. They return `None` only when
a coordinate is NaN or infinite. Only the coordinates passed in can be wrong,
not the decision made from them.

`orient2d(a, b, c)` is `Sign::Positive` if `a`, `b`, `c` turn anticlockwise,
`Sign::Negative` if clockwise and `Sign::Zero` if they lie on one line.

```rust
use numeric::{Sign, orient2d};

assert_eq!(orient2d([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]), Some(Sign::Positive));
assert_eq!(orient2d([0.0, 0.0], [1.0, 0.0], [0.0, -1.0]), Some(Sign::Negative));
// Exactly collinear, though a rounded determinant is not always zero here.
assert_eq!(orient2d([0.0, 0.0], [1.0, 1.0], [3.0, 3.0]), Some(Sign::Zero));
assert_eq!(orient2d([0.0, 0.0], [1.0, 0.0], [f64::NAN, 1.0]), None);
```

`orient3d(a, b, c, d)` is the same for which side of the plane through `a`,
`b`, `c` the point `d` is on. Positive is the side that `(b - a) × (c - a)`
points to.

### Coincidence

Two points coincide when they are strictly less than the linear tolerance
apart. Exactly a tolerance apart counts as apart. `Point3::coincides_with`
decides it exactly, through `numeric::coincident`, and a point with a
coordinate that is not finite coincides with nothing, itself included.
`Line::between` and `validate()` both decide through it, so one never accepts
points the other rejects.

```rust
use geometry::Point3;
use numeric::Tolerance;

let t = Tolerance::default(); // 1e-5 mm
let origin = Point3::new(0.0, 0.0, 0.0);
// Exactly 1e-5 mm away, as far as `f64` can say: not coincident.
assert!(!origin.coincides_with(Point3::new(t.linear(), 0.0, 0.0), t));
// The next `f64` below it: coincident.
assert!(origin.coincides_with(Point3::new(t.linear().next_down(), 0.0, 0.0), t));
```

Coincidence is not transitive: `a` and `b` can coincide, and `b` and `c`,
without `a` and `c`. `validate()` rejects a vertex that coincides with two
that do not coincide with each other.

The decision is exact for the coordinates given, but those coordinates are
already rounded. Far from the origin, where neighbouring `f64` values are
farther apart than the tolerance, a gap of one tolerance cannot be stored at
all; see the dynamic range in the docs of `Tolerance`.

## Geometry

Constructors check their input and return `Result<_, GeometryError>`.
Evaluation outside a shape's domain fails, and so does a result too large for
an `f64`: you get `GeometryError::Overflow`, never a point with infinite
coordinates.

```rust
use geometry::{Curve, Line, Point3};
use numeric::Tolerance;

let t = Tolerance::default();
let line = Line::between(Point3::new(0.0, 0.0, 0.0), Point3::new(3.0, 4.0, 0.0), t)?;
// A line's parameter is distance from its start, so this one runs over [0, 5].
assert_eq!(line.domain().end(), 5.0);
assert_eq!(line.evaluate(5.0)?, Point3::new(3.0, 4.0, 0.0));
assert!(line.evaluate(6.0).is_err());
# Ok::<(), geometry::GeometryError>(())
```

## Building a body

A body changes only through its Euler operators. Each one checks its input
and either succeeds or leaves the body as it was. The operators are:

| Operator | Method | Does |
|---|---|---|
| MVFS / KVFS | `make_vertex_face_shell` / `kill_vertex_face_shell` | Starts or removes a shell of one face bounded by one vertex. |
| MEV / KEV | `make_edge_vertex` / `kill_edge_vertex` | Adds or removes an edge to a new vertex. |
| MEF / KEF | `make_edge_face` / `kill_edge_face` | Splits a face in two with a new edge, or joins two. |
| KEMH / MEKH | `kill_edge_make_hole` / `make_edge_kill_hole` | Turns a bridge edge into a hole in a face, or joins a hole to the face's outer loop. |

A `Corner` says where in a loop a new edge goes: `Corner::LoneVertex(loop)`
for a loop with no edges yet, or `Corner::Before(halfedge)` for the start of
that halfedge.

Every edge needs its curve and the p-curve of each halfedge on the surface of
the face it bounds. `EdgeGeometry` carries them. The p-curve has the same
parameter as the curve, so on a plane a line's p-curve is a `Line2` with unit
velocity over the same domain.

This builds a square sheet: one square face on each side of the plane, sharing
four edges.

```rust
use geometry::{Frame, Line, Line2, Plane, Point2, Point3, Vector2, Vector3};
use numeric::Tolerance;
use std::sync::Arc;
use topology::{Body, Corner, EdgeGeometry, IdSource};

let t = Tolerance::default();
// The plane z = 0, with u along x and v along y.
let frame = Frame::new(
    Point3::new(0.0, 0.0, 0.0),
    Vector3::new(0.0, 0.0, 1.0),
    Vector3::new(1.0, 0.0, 0.0),
    t,
)?;
let side = geometry::ParameterRange::new(-10.0, 10.0)?;
let plane = Arc::new(Plane::new(frame, side, side, t)?);

// The line from `a` to `b`, with the same p-curve for both halfedges, since
// both are on this plane.
let edge = |a: Point3, b: Point3| -> Result<EdgeGeometry, geometry::GeometryError> {
    let line = Line::between(a, b, t)?;
    let length = (b - a).length();
    let direction = Vector2::new((b.x - a.x) / length, (b.y - a.y) / length);
    let pcurve = Arc::new(Line2::new(
        Point2::new(a.x, a.y),
        direction,
        geometry::ParameterRange::new(0.0, length)?,
    )?);
    Ok(EdgeGeometry {
        curve: Arc::new(line),
        along: pcurve.clone(),
        against: pcurve,
    })
};

let corners = [
    Point3::new(0.0, 0.0, 0.0),
    Point3::new(1.0, 0.0, 0.0),
    Point3::new(1.0, 1.0, 0.0),
    Point3::new(0.0, 1.0, 0.0),
];
let mut body = Body::new(IdSource::new());

// MVFS: one face, bounded by the vertex at the first corner.
let outer = body.make_vertex_face_shell(corners[0], plane)?;

// MEV three times: a path along three sides. Each call returns the halfedge
// to the new vertex; the next edge starts at the corner before its twin.
let first = body.make_edge_vertex(
    Corner::LoneVertex(outer),
    corners[1],
    edge(corners[0], corners[1])?,
)?;
let mut last = first;
for i in 1..3 {
    let twin = body.halfedges().get(last)?.twin();
    last = body.make_edge_vertex(Corner::Before(twin), corners[i + 1], edge(corners[i], corners[i + 1])?)?;
}

// MEF: close the square from the last corner back to the first. With no
// `FaceGeometry`, the new face is on the same plane.
let twin = body.halfedges().get(last)?.twin();
let front = body.make_edge_face(
    Corner::Before(twin),
    Corner::Before(first),
    edge(corners[3], corners[0])?,
    None,
)?;

// The new face winds anticlockwise about the plane's normal, so it faces up.
// The other is the back: it winds the other way, so its normal points into
// the solid, which is what a sense of `false` says.
let back = body.halfedges().get(body.halfedges().get(front)?.twin())?.parent_loop();
let back = body.loops().get(back)?.face();
body.set_face_sense(back, false)?;

assert_eq!(body.vertices().len(), 4);
assert_eq!(body.edges().len(), 4);
assert_eq!(body.faces().len(), 2);
assert!(body.validate(t).is_ok());
# Ok::<(), Box<dyn std::error::Error>>(())
```

[`crates/topology/tests/box.rs`](../crates/topology/tests/box.rs) builds a
box this way, and
[`crates/topology/tests/cylinder.rs`](../crates/topology/tests/cylinder.rs) a
cylinder with a seam.

## Reading a body

Entities refer to each other by `Handle`, which is valid only within the body
that made it. `body.vertices()`, `halfedges()`, `edges()`, `loops()`,
`faces()` and `shells()` look them up, and each entity's methods follow the
links: a halfedge's `twin()`, `next()`, `prev()`, `origin()`, `edge()` and
`parent_loop()`; a loop's `face()` and `boundary()`; a face's `outer_loop()`,
`inner_loops()` and `surface()`.

For anything that must outlive a rebuild, use the `StableId` from
`body.vertices().id(handle)` and the like. IDs come from an `IdSource`, and a
body never gives one out twice.

## Checking a body

`validate(tolerance)` is for a finished body. It checks that the links agree,
that the counts satisfy the Euler-Poincaré formula, that each shell is
connected, that every position is finite, and that vertex coincidence is
transitive (see [Coincidence](#coincidence)). It also checks
that each loop winds the right way in its face's (u, v) space: an outer loop
anticlockwise about the outward normal, and a hole clockwise. The winding is
decided exactly, from the p-curves' (u, v) positions. A loop that encloses no
area, such as a face with a spur, fails with `Fault::DegenerateLoop`. A loop
with any p-curve other than a `Line2` or `Circle2`, a loop that mixes arcs and
lines, and a loop with no edges are skipped, not failed. It does not check
that edges lie on their faces' surfaces.

Which way is outward is the face's sense. `Face::same_sense()` is `true` if
the surface normal points out of the solid and `false` if it points in. Faces
start with `true`, a face made by splitting another takes the sense of the one
it split, and `Body::set_face_sense(face, sense)` changes it. Setting the
sense does not rewind the loops; `validate()` reports a face whose loops and
sense disagree, with `Fault::WrongLoopWinding`.

A body that is part-built has no winding to check yet: a face with a spur has
no area. Check it with `validate_structure(tolerance)`, which is `validate`
without the winding check. `Body::from_record` uses it too, so that a record
saved before faces had a sense still loads. Call `validate` on a loaded body
that should be finished.

## Saving and loading

`body.record()` gives a `BodyRecord`: plain data, sorted by ID, with each
curve and surface as a record from the `records` crate. `Body::from_record(&record, ids,
tolerance)` rebuilds the body with the same IDs and checks its structure with
`validate_structure`, not its winding.

```rust
use topology::{Body, IdSource};
use numeric::Tolerance;

let body = Body::new(IdSource::new());
let record = body.record()?;
let loaded = Body::from_record(&record, IdSource::new(), Tolerance::default())?;
assert_eq!(loaded.record()?, record);
# Ok::<(), Box<dyn std::error::Error>>(())
```

With the `serde` feature, records serialize with serde. JSON is meant for
debugging and tests. Enable `serde_json`'s `float_roundtrip` feature, or
coordinates can come back one bit off.

A record keeps what each shape's constructor takes, and loading goes back
through the constructor. Lines and frames normalize their directions there,
so one that is not along an axis can come back with its last bit changed,
and again on each reload. Compare such geometry within tolerance.

Only the shapes listed above have records: `records` recognises a shape by
downcasting it through `as_any()`, and a shape it does not know has none.
A body that uses another `Curve`, `Curve2` or `Surface` cannot be saved, and `record()` fails with
`TopologyError::NoGeometryRecord`.

## Writing STEP

The `step` crate writes ISO 10303-21 (Part 21) files. `Part21Writer` takes a
`Header` and adds instances one at a time with `add(keyword, &[Value])`, which
returns the instance's `InstanceId` to use as a `Value::Reference` later. Every
value is checked as it goes in, so building a file can fail and
`Part21Writer::finish()` cannot. References may only point to instances already
added.

`write_ap242_header_and_context` starts an AP242 file: the header, a product
described by a `ProductSpec`, and millimetre, radian and steradian units with
a 3D representation context whose uncertainty is the length you pass in
(`context_uncertainty` takes the largest of a set of tolerances). It returns
the writer and the `ContextIds` that shapes will refer to; the doctest in the
crate's `//!` docs shows a complete call.

`export_body(&body, &options)` writes a whole body as an AP242 file. The body
must have exactly one shell, and every edge and face must have a shape record
(lines, circles, planes and cylinders). `ExportOptions` carries the product,
the time stamp and the uncertainty, so the same body always gives the same
file. A shell whose faces all lie on one plane or one cylinder, such as the
two-sided sheet, is written as an `OPEN_SHELL` in a surface model; any other
shell as a `CLOSED_SHELL` in a `MANIFOLD_SOLID_BREP`. Each entity made from a
kernel entity is named `rcad:<n>` after its stable ID.

## Reading STEP

`step::read(&bytes)` reads any Part 21 file into a `Part21File` of untyped
instances. `import_body(&file, &options, ids)` builds the body in it, from the
entities `export_body` writes, and fails with an `ImportError` naming the
keyword and instance number of the first entity it cannot use.

The body is built and checked at `options.tolerance`, by default
`IMPORT_LINEAR_TOLERANCE_MM` (1e-4 mm), ten times looser than the kernel's.
A vertex or a curve off its curve or surface by strictly less is accepted as
it is; at the tolerance or more it is an error. The result carries the
tolerance, to pass to `validate()` later. P-curves and surface domains are
worked out, since the file has none. Stable IDs are read back from the
`rcad:<n>` names when every entity has one and `ids` has given none of them
out, and are fresh from `ids` otherwise; `ImportedBody::ids` says which.

The `topology` crate this guide is tested from does not depend on `step`, so
this example is marked as text here and runs as a doctest of the `step`
crate, in its `//!` docs. `crates/step/tests/usage.rs` checks that the two
copies match.

```text
use step::{IdOrigin, ImportOptions, import_body, read};
use topology::IdSource;

let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/box.stp");
let file = read(&std::fs::read(path)?)?;
let imported = import_body(&file, &ImportOptions::default(), IdSource::new())?;
assert_eq!(imported.body.faces().len(), 6);
assert_eq!(imported.ids, IdOrigin::Restored);
assert_eq!(imported.tolerance.linear(), 1e-4);
assert!(imported.body.validate(imported.tolerance).is_ok());
```

## Examples

Two runnable examples in
[`crates/topology/examples/`](../crates/topology/examples) save and load
bodies as JSON. Both need the `serde` feature.

`make_bodies` builds a square sheet, a unit box and a cylinder with the Euler
operators, and writes each as pretty JSON into a directory:

```bash
cargo run -p topology --features serde --example make_bodies -- out
```

`modify` loads a body, splits its first four-sided planar face along a
diagonal with one MEF, validates, prints the counts before and after, and
writes the result:

```bash
cargo run -p topology --features serde --example modify -- crates/topology/examples/data/square_sheet.json out/split.json
```

Their output is checked in under
[`crates/topology/examples/data/`](../crates/topology/examples/data), and
`crates/topology/tests/examples.rs` checks that the examples still write it
byte for byte.
