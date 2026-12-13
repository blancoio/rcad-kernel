# Reference guide

How the rcad kernel is built and why: each mechanism, the invariants it
keeps, the algorithm and where it comes from, and where the code is.

It sits between the other docs:
- [usage.md](../usage.md) shows how to call the kernel;
- [design.md](../design.md) says what the kernel must do;
- [decisions.md](../decisions.md) records each choice and what was rejected.

This guide explains the mechanisms and links to the decisions instead of
repeating them.

**Status: scaffold.** The chapters below are outlines. They are filled in
after the code graph is built (see STATUS.md).

## Chapters

- [Architecture](01-architecture.md): The crates, what depends on what, and how data flows from building a body to validating, saving and exporting it.
- [Exact predicates](02-exact-predicates.md): `orient2d`, `orient3d` and vertex coincidence: how each gives the exact answer for its `f64` inputs.
- [Tolerances](03-tolerances.md): The `Tolerance` model: what is compared with a tolerance, what is exact, and the limits of `f64`.
- [Topology](04-topology.md): The half-edge structure, arenas and stable IDs, the Euler operators, and face sense.
- [Validation](05-validation.md): What `validate()` and `validate_structure()` check, each fault, and the loop-winding rule.
- [Curves and surfaces](06-curves-and-surfaces.md): The analytic shapes, the `Curve`, `Curve2` and `Surface` contracts, breaks and derivatives.
- [NURBS](07-nurbs.md): Knot vectors, basis functions, de Boor evaluation, and (as they land) derivatives and surfaces.
- [Fitting](08-fitting.md): Curve and surface fitting: parameters, the least-squares solver and its checks.
- [STEP](09-step.md): Part 21 reading and writing, and the AP242 mapping for export and import.

## Conventions

- **Merged or planned.** A chapter describes only what is merged on `main`
  or `gpullela/dev`. Anything planned says "planned, task N" and links
  [plan.md](../plan.md).
- **Code.** Point to code as `crates/<crate>/src/<file>.rs`, plus the item
  name. Not by line number, since line numbers drift.
- **Citations.**
  - Each chapter ends with a numbered `## References` list, cited inline as
    [1], [2].
  - Every source must be real and checked: either named in design.md or
    decisions.md, or opened and confirmed. An unchecked source is marked
    "(source to confirm)", never guessed. No made-up DOIs, pages or URLs.
- **Own words.** Ideas from papers and other kernels are restated, with
  attribution. At most one short quotation per chapter. No code or comments
  from other CAD kernels (see CLAUDE.md, "Prior art").
