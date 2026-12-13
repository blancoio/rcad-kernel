# STEP

Part 21 reading and writing, and the AP242 mapping for export and import.

**Status: first draft.**

The `step` crate (`crates/step/`) is merged for tasks 34 to 37: the Part 21
writer, the AP242 header and context, export of analytic bodies, the Part 21
reader, and import of the bodies the exporter writes. It supports lines,
circles, planes and cylinders. B-spline curves and surfaces on export and
import, with fitted p-curves, and spheres, cones and tori, are not tasks yet
(see the end of the STEP track in [plan.md](../plan.md)).

It sits over `geometry`, `numeric` and `topology`, so the core never depends
on a file format ([design.md](../design.md#step-iso-10303-ap242)). It has no
third-party dependency: Part 21 is a small grammar, and a STEP crate would
bring a whole generated schema ([PR #55](../decisions.md#pr-55--2026-12-12)).

How the standards are used. ISO 10303-21 defines the text encoding of a file
(Part 21): a header section and a data section of numbered instances.
ISO 10303-42 defines the geometric and topological entities, and AP242
(ISO 10303-242) is the application protocol whose schema the file declares.
This chapter describes what the code reads and writes in its own words; it
does not reproduce those standards, which were not available to this guide's
author beyond the points listed under References.

## Part 21 syntax: writer and reader

**The file.** A file is `ISO-10303-21;`, a `HEADER;` section of three
entities (`FILE_DESCRIPTION`, `FILE_NAME`, `FILE_SCHEMA`), a `DATA;` section
of instances written `#n=KEYWORD(parameters);`, and `END-ISO-10303-21;`. A
complex instance, one number with several keyword parts, is written
`#n=(A() B(1));`. Parameters are one of integer, real, string, enumeration
(`.T.`), reference (`#12`), list, `$` (not given), `*` (derived), or a typed
value (`LENGTH_MEASURE(1.E-5)`). `Value` (`value.rs`) holds exactly these, and
both the writer and the reader use it.

**The writer.** `Part21Writer` (`writer.rs`) is built from a `Header`, and
`add(keyword, &[Value])` and `add_complex` append instances and return their
`InstanceId`. `Part21Writer::finish` returns the text and cannot fail,
because everything is checked on the way in: keyword and enumeration
grammar, real finiteness, string length, header field lengths and the time
stamp's form, and references. A failed `add` adds nothing and uses no id.
Instance ids start at 1. References may only point to instances already
added: Part 21 allows forward references, but the writer always knows its
targets first, so a forward reference is a bug
([PR #66](../decisions.md#pr-66--2026-12-12)). `InstanceId` has no public
constructor, so an id can only come from a writer or from the reader.

Text rules are in `text.rs`:

- `encode_string` writes ASCII only. A quote is doubled and a backslash
  doubled; a control character is written `\X\hh`, and other non-ASCII
  characters as `\X2\...\X0\` (16-bit code units) or `\X4\...\X0\` (32-bit). `\S\` is never used because
  it depends on a code page. An encoded string of more than 32769 characters
  (quotes included) is `StringTooLong`.
- `encode_real` always writes a `.`, as the grammar needs. Magnitudes from
  1e-4 up to (not including) 1e16, and zero, are written plainly; others in
  exponent form with an upper-case `E` (`1.E-5`). Rust prints the shortest
  digits that read back to the same bits, so a real round-trips exactly. NaN
  and infinities are errors.

**The reader.** `read(&bytes)` returns a `Part21File` (`reader/mod.rs`):
`header: Vec<RawEntity>` and `instances: Vec<RawInstance>`, each instance with
its `parts`, a `complex` flag and the line and column of its `#`. It is
untyped: it knows the exchange syntax and nothing of any application protocol
([PR #82](../decisions.md#pr-82--2026-12-12)). `instance(n)` and
`header_entity(keyword)` look things up. The parser is a recursive-descent
parser (`reader/parse.rs`) that skips `/* */` comments between tokens.
Rules worth knowing, all recorded with their rejected alternatives in PR #82:

- Reals follow the Part 21 grammar exactly: a digit, a `.`, optional digits,
  an optional upper-case `E` with sign and digits. `1E5`, `.5` and `1.5e3`
  are errors, so the reader accepts exactly what the writer writes. The text
  goes to `f64::from_str`, which rounds correctly. A real that overflows is
  `RealOutOfRange`; one that underflows reads as zero. Integers outside `i64`
  are `IntegerOverflow`.
- Strings decode the inverse of `encode_string`, and also `\S\c` (read as
  ISO 8859-1 shifted up 128), `\PA\` (no effect), a surrogate pair inside
  `\X2\`, lower-case hex digits and raw UTF-8. `\PB\` to `\PI\`, which switch
  code pages, are refused as `UnsupportedDirective`, since guessing would give
  wrong text silently.
- Keywords and enumeration names are upper case only. Only a `DATA;` section
  is read; `DATA(...)`, a second `DATA`, `ANCHOR`, `REFERENCE` and `SIGNATURE`
  are `UnsupportedSection`. A reference in the header is an error.
  Forward references are fine, and a reference to an undefined instance is
  `DanglingReference`, checked after the syntax, so a syntax error later in
  the file is reported first.
- Robustness: values nest at most `ReadLimits::max_nesting_depth` (default
  64, with a hard cap of 128 whatever the caller passes, because a debug
  build overflowed a 2 MiB stack between 500 and 750 levels) and the input is
  at most `max_input_bytes` (default 256 MiB). The whole file is held in
  memory.
- Errors are `ReadError { kind, line, column, offset }` and never panic.
  Lines end at `\n`; columns count bytes from 1.

The malformed-input corpus, the golden round trip and the string and real
property tests are in `crates/step/tests/` (`reader_malformed.rs`,
`reader_roundtrip.rs`, `strings.rs`, `reals.rs`).

## The AP242 header and context

`write_ap242_header_and_context(header, &product, uncertainty_mm)`
(`context.rs`) starts an AP242 file: the three header entities, the product
structure (`APPLICATION_CONTEXT`, `APPLICATION_PROTOCOL_DEFINITION`,
`PRODUCT_CONTEXT`, `PRODUCT`, `PRODUCT_RELATED_PRODUCT_CATEGORY`,
`PRODUCT_DEFINITION_FORMATION`, `PRODUCT_DEFINITION_CONTEXT`,
`PRODUCT_DEFINITION`, `PRODUCT_DEFINITION_SHAPE`), millimetre, radian and
steradian unit instances, an `UNCERTAINTY_MEASURE_WITH_UNIT`, and a complex
3D representation context that ties the uncertainty and units together. It
returns the writer and `ContextIds` that shape instances refer to. The unit
test `golden` in `context.rs` holds the exact text produced for a known
input.

Decisions ([PR #66](../decisions.md#pr-66--2026-12-12)):

- **Schema.** `FILE_SCHEMA` holds `AP242_FILE_SCHEMA`: the AP242 long-form
  name plus the object identifier `{ 1 0 10303 442 7 1 4 }` that marks
  Edition 4. The owner picked name plus Edition 4. The bare name, without the
  identifier, was rejected; a reader that ignores the identifier still
  accepts the name. The name is `AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF`.
  design.md says the schema name is "taken from the standard when the writer
  is built, not from memory or another kernel's output"; `context.rs` says it
  was taken from the schema source ISO publishes (see References [2]).
- **Uncertainty.** The file's length uncertainty is the *largest* of the
  tolerances involved (`context_uncertainty`), not the smallest or a fixed
  default: a reader that merges within the stated uncertainty must not see two
  vertices as apart that the kernel treated as one. Entities carry no
  per-entity tolerance yet, so at export the caller passes the value in
  `ExportOptions` (PR #81).
- **Protocol year.** `AP242_APPLICATION_PROTOCOL_YEAR` is 2014, which the
  source marks as unverified: public sources did not say which year to use
  ([enhancements.md](../enhancements.md#checking-against-a-real-reader)).

Revisit lines, in PR #66: if a reader rejects the Edition 4 identifier, drop
it from the one constant; if readers merge vertices the kernel keeps apart,
change `context_uncertainty`.

## Entity mapping on export

`export_body(&body, &options)` (`export.rs`) is the whole of export
([PR #81](../decisions.md#pr-81--2026-12-12), task 35). It fails before
returning any text for a body with no shell, several shells (a void has no
mapping yet), an empty shell, a shape with no record (`NoRecord`, naming the
edge or face holding it) or a broken loop. It does not validate the body;
callers run `validate()` first. Shapes are read through their records, only in
`shapes.rs`, so task 23a (records moving to their own crate, planned) changes
one module there and `import/assemble.rs`.

| Kernel | STEP entities written |
|---|---|
| Vertex | `VERTEX_POINT` on a `CARTESIAN_POINT` |
| Edge and its curve | `EDGE_CURVE` on a `LINE` (with a `VECTOR` of magnitude 1 on a `DIRECTION`) or a `CIRCLE` (on an `AXIS2_PLACEMENT_3D`) |
| Halfedge | `ORIENTED_EDGE`; orientation says whether the halfedge runs along its edge's curve |
| Loop of halfedges, or lone vertex | `EDGE_LOOP`, or `VERTEX_LOOP` |
| Outer and inner loops | `FACE_OUTER_BOUND` and `FACE_BOUND` |
| Face | `ADVANCED_FACE` on a `PLANE` or `CYLINDRICAL_SURFACE`, with the face's `same_sense` |
| Shell | `CLOSED_SHELL` or `OPEN_SHELL` |

The `EDGE_CURVE` always runs the way its curve's parameter does, so its
`same_sense` is written true. p-curves are left out: AP242 allows a B-rep
without them and most readers compute their own
([design.md](../design.md#step-iso-10303-ap242), PR #55). The face's
`same_sense` maps one to one onto STEP's `same_sense` for an `ADVANCED_FACE`
([PR #71](../decisions.md#pr-71--2026-12-12) and
[PR #72](../decisions.md#pr-72--2026-12-12)).

Stable IDs travel in entity names, as `rcad:<n>`, on every entity made from a
kernel entity: vertices, edges, oriented edges, loops, faces and the shell.
Geometry, bounds and the product entities stay unnamed. Rejected: empty
names, which would give every entity a new ID on re-import. IDs are unique
across kinds, so the number alone suffices; the prefix keeps them apart from
names another tool wrote.

Output is reproducible. Faces are written in order of stable ID, each loop
from its halfedge with the lowest ID, and vertices, edges and curves where a
face first uses them (the writer allows only backward references). Arena
order would change when slots are reused. The time stamp and the uncertainty
come from `ExportOptions`, so the exporter reads no clock. One `PLANE` or
`CYLINDRICAL_SURFACE` is written per face even where faces share a surface.
Negative zero is written as `0.0` in points and directions. Golden files for
a square sheet, a box and a cylinder are in `crates/step/tests/golden/` and
are produced by `cargo run -p step --example to_step -- <directory>`
(`examples/to_step.rs`); `tests/export.rs` compares them.

## Open and closed shells

The design maps a closed shell to a `MANIFOLD_SOLID_BREP` and an open one to a
`SHELL_BASED_SURFACE_MODEL` holding an `OPEN_SHELL`. In this kernel every edge
has two halfedges, so no shell has a boundary and a boundary test cannot tell
them apart. The rule used instead (`is_sheet` in `shapes.rs`, PR #81): a
shell is open when all its faces lie on one surface that cannot enclose a
volume alone, which today means one plane or one cylinder. design.md says
"closed" without saying how the halfedge structure shows it; this is the
reading taken. Rejected: a signed-volume test, which needs integrals over
every surface. `SurfaceShape::can_enclose_alone` is a match with no
catch-all arm, so adding a sphere or torus will stop compilation until the
case is decided.

Both faces of a two-sided sheet are written, each with its own `same_sense`,
since writing only the front face would lose the back and import as a
different body. An open body's representation is a
`MANIFOLD_SURFACE_SHAPE_REPRESENTATION`, and a closed one's is an
`ADVANCED_BREP_SHAPE_REPRESENTATION`; the first is not checked against an
independent reader, nor is two coincident opposite faces in one `OPEN_SHELL`
([enhancements.md](../enhancements.md#checking-against-a-real-reader)).

## Import and its tolerance (task 37)

`import_body(&file, &options, ids)` (`import/mod.rs`,
[PR #89](../decisions.md#pr-89--2026-12-12)) returns an `ImportedBody`
(`body`, `tolerance`, and `ids: IdOrigin`) or an `ImportError`. It reads the
entities the exporter writes, plus a few equivalent forms (an `EDGE_CURVE` or
a bound marked `.F.`, one plain `FACE_BOUND` as a face's outer bound,
integers where reals are meant). Other bodies (`BREP_WITH_VOIDS`,
`FACETED_BREP`, and so on) are refused by name. Every error about an entity
names its keyword and instance number, as the design requires; nothing is
skipped and nothing is repaired. The pipeline is four steps:

1. `import/model.rs` finds the one body and reads its entities into plain
   data: vertices, edges, halfedges, loops and faces, and their links. The
   length unit of the representation holding the body must be the
   millimetre, or the import is refused rather than converted.
2. `import/pcurves.rs` works out what the file leaves out, in closed form:
   where each edge's curve is trimmed, each halfedge's p-curve, and a domain
   for each surface.
3. `import/gaps.rs` checks the gaps.
4. `import/assemble.rs` builds a `BodyRecord` and passes it to
   `Body::from_record`, then the body is validated at the import tolerance.
   Rejected: building through Euler operators, which would need the order of
   construction recovered from the file. Topology gained only
   `StableId::new`, `IdSource::last` and a public `IdSource::next_id`.

**P-curves.** Every halfedge needs one, since a trimmed surface needs its
boundary in the surface's own space ([design.md](../design.md#topology-representation),
[PR #55](../decisions.md#pr-55--2026-12-12)), and a file seldom has them.
They share their edge curve's parameter. On a plane, a line maps to a `Line2`
and a circle to a `Circle2`, anticlockwise when the circle's axis faces the
plane's normal. On a cylinder, a line along the axis maps to a fixed `u`, and
a circle about it to a fixed `v`, running with `u` when its axis faces the
cylinder's. A p-curve file entity (`SURFACE_CURVE`, `PCURVE`) is refused, not
read. On a cylinder each p-curve is shifted by whole turns to start where the
one before it ended, the first starting at its vertex's angle in `(-pi, pi]`,
so a seam's two sides come out a turn apart without the seam being found. A
face just over a full turn can then fail `Cylinder::new`
([enhancements.md](../enhancements.md#a-cylinder-face-just-over-a-full-turn)).
Surface domains are the smallest rectangle round the face's p-curves (a
circle counts as a whole circle), widened by the linear tolerance in
millimetres; a cylinder's angle is not widened, so a full turn stays one.
Splines would need fitted p-curves, which is why spline import waits for
phase 5.

**The import tolerance.** The default is `IMPORT_LINEAR_TOLERANCE_MM`, 1e-4
mm, ten times the kernel's 1e-5, with the kernel's angular tolerance; the
caller may pass another in `ImportOptions`. design.md takes 1e-4 from
OpenCascade's STEP reader, "strict internally, forgiving at the door". The
file's own `UNCERTAINTY_MEASURE_WITH_UNIT` is not used: it is the writer's
claim, not a margin for dirty input, and our own files say 1e-5, which would
remove the looser door. Rejected also: the larger of the two, which makes the
boundary depend on each file.

**Where it is stored.** Once, for the whole body, in `ImportedBody::tolerance`;
every curve and surface is built with it and the body is validated at it.
This deviates from design.md, which says imported entities keep the looser
value as their own per-entity tolerance (Tier 2). Entities have no tolerance
field yet and `validate()` takes one tolerance, so a per-entity value would
change topology's types and records for nothing that reads it. Pass
`ImportedBody::tolerance` to `validate()` later
([enhancements.md](../enhancements.md#import-tolerance-held-once-per-body)).

**The gap rules.** A gap strictly under the tolerance (`<`) is accepted and
kept as it is; at or over is an error, as vertex coincidence is
([02-exact-predicates.md](02-exact-predicates.md)).

- A vertex is compared with the point where its edge's curve is trimmed for
  it, exactly, through `coincides_with` (`VertexOffCurve`). The curve is
  trimmed where its vertex projects; the vertex is kept where the file puts
  it. Snapping vertices onto curves was rejected as repair.
- A curve against a surface is compared in `f64`, as tolerant modelling
  (`CurveOffSurface`): the farthest its trimmed part can be, in closed form.
  It is exact for a line on a plane and an upper bound in the other three
  cases (`distance` in `gaps.rs`). A NaN gap counts as a gap.

**Stable IDs.** IDs are restored from the `rcad:<n>` names only when every
entity of the body has one, no two are the same, and the given `IdSource` has
given out none of them; otherwise every entity gets a fresh ID.
`ImportedBody::ids` is `IdOrigin::Restored` or `Fresh` and says which. Always
fresh would make STEP useless as persistence; a mix of named and fresh would
give a partly edited file an identity rule nobody asked for; and restoring
into a source that may already have used those IDs could give two entities one
ID.

Usage is in [usage.md](../usage.md#reading-step), and the same example runs
as a doctest in the `//!` docs of `crates/step/src/lib.rs`
(`crates/step/tests/usage.rs` keeps the two copies equal). Round-trip tests
are in `crates/step/tests/import.rs`, and the gap boundary tests (at, just
under and just over the tolerance) in `crates/step/tests/import_gaps.rs`.

## References

1. ISO 10303-21 (Part 21, the clear-text encoding), ISO 10303-42 (geometric
   and topological representation) and ISO 10303-242 (AP242, Edition 4 is the
   target). Named in [design.md](../design.md#references). Not opened for this
   guide; the descriptions above restate what the kernel's code and
   decisions say it implements, and the grammar rules are those the reader and
   writer tests check (source to confirm for any detail of the standards
   themselves). The code's notes say the Part 21 reader was written from the
   Part 21 grammar and the importer from ISO 10303-42's entity definitions,
   without reading another reader (PR #82, PR #89).
2. ISO TC184/SC4 AP242 EXPRESS long form, published by ISO at
   `https://standards.iso.org/iso/ts/10303/-442/ed-7/tech/express/mim_lf.exp`,
   cited in the source of `context.rs` as where the schema name was taken
   from. Opened with WebFetch for this guide: its `SCHEMA` statement is named
   `Ap242_managed_model_based_3d_engineering_mim_lf` (the same name as
   `AP242_SCHEMA_NAME`, case aside) and it is titled for ISO/TS 10303-442. In
   the first 100,000 characters read (of about 2.5 million) no object
   identifier and no edition number appeared, so the `{ 1 0 10303 442 7 1 4 }`
   identifier was not confirmed from this page (source to confirm).
3. OpenCascade's STEP reader default of 1e-4 mm, cited in design.md and
   PR #89 as the source of the import tolerance. Not re-checked
   (source to confirm).
