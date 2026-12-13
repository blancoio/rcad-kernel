# Architecture

The crates, what depends on what, and how data flows from building a body to validating, saving and exporting it.

**Status: first draft.**

## Crates and dependencies

The kernel is a Cargo workspace of seven crates under `crates/`. The
dependency arrows below are read from each crate's `Cargo.toml` at this
commit (`[dependencies]` only; test-only dependencies are left out).

```mermaid
flowchart LR
    numeric
    geometry --> numeric
    nurbs --> geometry
    fit --> geometry
    fit --> nurbs
    topology --> geometry
    topology --> numeric
    step --> topology
    step --> geometry
    step --> numeric
```

| Crate | Holds | Chapter |
|---|---|---|
| `numeric` | `Tolerance`, the exact predicates `orient2d`, `orient3d` and `coincident`. No dependencies at all. | [02](02-exact-predicates.md), [03](03-tolerances.md) |
| `geometry` | Points and vectors, the `Curve`, `Curve2` and `Surface` traits, `Line`, `Circle`, `Plane`, `Cylinder`, the p-curves `Line2` and `Circle2`, and the saved form of each shape (`CurveRecord`, `Curve2Record`, `SurfaceRecord`). | [06](06-curves-and-surfaces.md) |
| `nurbs` | Knot vectors and NURBS curves in model space (`NurbsCurve`) and parameter space (`NurbsCurve2`). Depends on `geometry` only. | [07](07-nurbs.md) |
| `fit` | Fitting tolerance, parameterization, the banded least-squares solver. Depends on `geometry` and `nurbs`. | [08](08-fitting.md) |
| `topology` | `Body` and its entities, arenas and stable IDs, the Euler operators, `validate()`, and `BodyRecord`. | [04](04-topology.md), [05](05-validation.md) |
| `step` | Part 21 reading and writing, `export_body`, `import_body`. | [09](09-step.md) |
| `shape-checks` | Shared contract checks that tests of every `Curve` and `Surface` implementor call. Test support: it panics on a broken contract, by design. | [06](06-curves-and-surfaces.md) |

Three rules follow from the arrows.

- **Topology never names a concrete shape.** `topology` holds curves and
  surfaces as `Arc<dyn Curve + Send + Sync>` and the like
  (`crates/topology/src/entities.rs`, `Edge`, `Face`, `HalfEdge`), so adding a
  shape to `geometry` or `nurbs` does not touch it (design.md, Geometry
  layer; `Arc` is decisions.md, PR #8).
- **The core never depends on a file format.** `step` sits above `topology`;
  nothing below imports it (design.md, STEP).
- **Third-party code is optional.** The only external dependency is `serde`,
  behind a `serde` feature of `geometry` and `topology`, off by default
  (decisions.md, PR #33). `serde_json` is a test dependency.

Two things in design.md's crate layout do not exist yet. The `records` crate,
which would own the record enums above `geometry` and `nurbs`, is planned,
task 23a in [plan.md](../plan.md); today the records live in
`crates/geometry/src/record.rs` and `crates/topology/src/record.rs`
(decisions.md, PR #33 and PR #63). The `kernel` and `tessellate` crates are
later phases.

## Data flow: build, validate, save, export

```
 Euler operators ──► Body ──► validate() ──► record() ──► BodyRecord ──► JSON (serde)
   (topology)         │          │                              │
                      │          └──► export_body() ──► Part 21 / AP242 text
                      │
 import_body() ───────┘  (read → build → from_record → validate at the import tolerance)
```

1. **Build.** A `Body` is changed only by its Euler operators
   (`crates/topology/src/euler.rs`). Other crates get shared references to its
   arenas and entity fields are crate-private, so nothing can wire handles by
   hand (decisions.md, PR #8). Each edge is given its 3D curve and the
   p-curve of each halfedge, as an `EdgeGeometry`. The operators check
   structure, not geometry (PR #14). See [chapter 04](04-topology.md).
2. **Validate.** `Body::validate(tolerance)` is the check for a finished body.
   `validate_structure(tolerance)` is the same without the winding check, for
   a body part-built with the operators (decisions.md, PR #73). See
   [chapter 05](05-validation.md).
3. **Save and load.** `Body::record()` turns a body into a `BodyRecord`, plain
   data whose links are stable IDs. `Body::from_record` rebuilds it, then runs
   `validate_structure`, not `validate`, so a record saved before faces had a
   sense still loads (decisions.md, PR #34 and PR #73). JSON through `serde`
   is a debug and test format, with no stability promise (design.md,
   Serialization).
4. **Export.** `step::export_body` reads a finished body and writes AP242
   text. It does not validate: its docs say to call `Body::validate` first
   (`crates/step/src/export.rs`). It fails if the body is not exactly one
   shell or if any shape has no record.
5. **Import.** `step::import_body` goes the other way. It builds a record from
   the file's entities, calls `Body::from_record`, then calls
   `Body::validate` at the import tolerance
   (`crates/step/src/import/assemble.rs`). It therefore only returns bodies
   that pass the full check at the looser tolerance, which it hands back in
   `ImportedBody::tolerance`.

Units are millimetres and radians throughout (design.md, Conventions).

## Errors: one type per crate

Every fallible operation returns `Result` with a typed error that belongs to
the crate that raises it. The decision is decisions.md, PR #18 (for
`ToleranceError`) and PR #3 (for `GeometryError`): a shared kernel-wide error
was rejected because two crates' errors still share no variant.

| Crate | Error types |
|---|---|
| `numeric` | `ToleranceError`. The predicates return `Option` instead: `None` means a coordinate was NaN or infinite (decisions.md, PR #37). |
| `geometry` | `GeometryError`. |
| `nurbs`, `fit` | `NurbsError`, `FitError`. |
| `topology` | `TopologyError` for operators, arenas and IDs; `ValidationError { fault, entity }` for `validate()`; `LoadError` for `from_record`, which wraps `GeometryError`, `TopologyError` and `ValidationError`. |
| `step` | `StepError` (writing), `ReadError` (reading), `ExportError`, `ImportError`. Import names the entity's keyword and instance number. |

Higher-level errors wrap lower ones rather than flatten them: `ExportError`
carries a `TopologyError`, and `ImportError::Invalid` carries a `Fault`.
`TopologyError`, `Fault` and `LoadError` are marked `#[non_exhaustive]`, so
adding a variant is not a breaking change (`crates/topology/src/error.rs`,
`validate.rs`, `record.rs`). `GeometryError` is not.

## No panics on bad input, and why (FFI)

The kernel is meant to be called over FFI, and a panic cannot safely unwind
across that boundary (design.md, Error handling and FFI constraints). So bad
input is an error value, never a panic, and panics are for bugs.

What the code shows at this commit, from a search of non-test code in
`crates/*/src`:

- There is no `unsafe` and no `#[allow]` in library code.
- The one `expect` in library code is `Tolerance::default()`, on constants
  that are positive and finite (`crates/numeric/src/tolerance.rs`).
- `shape-checks` panics on purpose, since it is test support.
- Non-finite and overflowing input is turned into an error at the point it is
  made: `GeometryError::Overflow` (decisions.md, PR #41),
  `TopologyError::NonFinitePosition` (PR #28), and `None` from the predicates.
- A failing Euler operator removes what it added, so the caller keeps the
  body it passed in (decisions.md, PR #14).
- A stable-ID source that runs out returns `IdsExhausted`, and an arena slot
  that runs out of generations is retired, rather than either wrapping
  (decisions.md, PR #8 and PR #12).

The search did not look at slice indexing, which can panic if an internal
invariant is broken; the design allows that for genuine bugs.

There is no global mutable state. The one shared counter, `IdSource`, is an
explicit `Arc<AtomicU64>` that the caller creates and passes to each body
(`crates/topology/src/stable_id.rs`), so several kernels can coexist in one
process. CI also builds the libraries for wasm32, aarch64 Linux and iOS and
tests on 32-bit Linux, to catch platform assumptions early (decisions.md,
PR #74).

## References

1. docs/design.md, sections Crate layout, Geometry layer, Error handling and
   FFI constraints. Read in full; every statement above was checked against
   the code named beside it.
2. docs/decisions.md, PR #3, #8, #12, #14, #18, #28, #33, #34, #37, #41, #63,
   #73, #74. Read in full.
