rcad is a cross-platform B-rep CAD kernel written in Rust.

> **Experimental research project, work in progress.** APIs may change at any
> time and rcad is not ready for production use.

## What works

Phase 1 is done. It covers:
- Lines, circles, planes and cylinders, with p-curves in each surface's
  parameter space.
- A halfedge boundary representation, changed only through Euler operators.
- A validator for the structure the operators build.
- Saving and loading bodies as records, with JSON through the optional
  `serde` feature.
- Runnable examples that build, modify and save bodies as JSON; see
  [docs/usage.md](docs/usage.md#examples).

There are no Boolean operations, no exact predicates and no file formats yet.
[docs/STATUS.md](docs/STATUS.md) has the details.

[docs/usage.md](docs/usage.md) shows how to build and check a body. Its
examples run as tests.

## Layout

| Crate | Holds |
|---|---|
| [`numeric`](crates/numeric) | Tolerances and orientation predicates |
| [`geometry`](crates/geometry) | Points, vectors, curves, surfaces and p-curves |
| [`topology`](crates/topology) | Bodies, Euler operators, validation and records |

## Building and testing

Use the stable Rust toolchain. CI runs these commands:

```bash
cargo fmt --all --check
```

```bash
cargo clippy --all-targets --all-features -- -D warnings
```

```bash
cargo test --all-features --workspace
```

Plain `cargo test` skips the tests that need the `serde` feature.

## Status

[docs/STATUS.md](docs/STATUS.md) is the source of truth for current progress.
Agents working here read it before starting and update it in every pull
request into `main`.

- [Progress](docs/STATUS.md)
- [Usage](docs/usage.md)
- [Plan](docs/plan.md)
- [Design](docs/design.md)
- [Decisions](docs/decisions.md)
