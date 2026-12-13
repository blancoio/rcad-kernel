# README guide

How README.md is laid out and written, so changes keep it consistent. Change
this guide in the same PR as any change to that layout.

## Purpose

The README is the front page. A reader should learn three things in under a
minute: what rcad is, what works today, and how to try it. Detail belongs in
docs/: [usage.md](usage.md) for the API, [STATUS.md](STATUS.md) for progress,
[plan.md](plan.md) and [design.md](design.md) for where it is going. Link to
them rather than copy them.

## Sections, in order

1. **Header.** Centred block with:
   - the name;
   - a one-line description;
   - badges: CI, licence, Rust edition, status;
   - a row of doc links.
2. **Warning callout** (`> [!WARNING]`) saying the project is experimental.
   Remove it only when the owner says rcad is ready for use.
3. **Pitch.** One paragraph on what rcad is, then a short bold-led list of
   principles. Each principle must be true of the code today.
4. **At a glance.** A feature table with these markers:
   - ✅ done;
   - 🚧 in progress: at least one task merged or under way;
   - 🔜 planned with tasks, none started;
   - 💤 later, not yet decomposed.

   Third column: the phase or track it belongs to.
5. **A first body.** One small Rust example, run as a doctest (see below).
6. **Try the examples.** Commands for the runnable examples, each in its own
   `bash` block, followed by their real output in a `text` block.
7. **How it fits together.** A Mermaid diagram of the crates and their
   dependencies, the crate table, and the planned crates.
8. **Roadmap.** A Mermaid diagram of phases and tracks, with arrows for real
   dependencies only, plus one or two lines on what can run in parallel.
9. **Building and testing.** The exact commands CI runs, each in its own
   `bash` block.
10. **Contributing and licence.**

## Rules

- **Code that runs.** Every Rust block in the README is a doctest, hooked in
  by `#[doc = include_str!("../../../README.md")]` in
  `crates/topology/src/lib.rs`. Untagged and `rust` blocks are compiled and
  run. Mark anything that is not Rust (`bash`, `text`, `mermaid`). After
  changing the example, break one assertion and check that the doctest fails.
- **Output is real.** Paste output from an actual run. If it is shortened,
  say so in the text before it.
- **Keep the example short.** At most about 40 lines. Longer walkthroughs
  go in usage.md, which also runs as doctests.
- **Update with the work.** When a task changes what works, the same PR
  updates the feature table and, if needed, the diagrams. When a phase
  starts, its row and its roadmap node get 🚧. When it completes, both get
  ✅.
- **No numbers that go stale.** Test counts and task tallies live in
  STATUS.md, not here. For live progress, link to STATUS.md on
  `gpullela/dev`, where work lands first.
- **Renders on GitHub.** Use only GitHub-flavoured Markdown: tables,
  callouts, Mermaid, and plain HTML for centring. No images that need
  hosting outside the repository.
- **Prose style.** Plain and short. Present tense for what exists, future
  for what is planned, and never describe planned work as done.
