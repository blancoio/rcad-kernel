# Contributing

Thank you for your interest in rcad.

For now, pull requests are only accepted from repository collaborators. Pull
requests from anyone else will be closed without review.

Every contributor other than the project owner must agree to the
[Contributor License Agreement](CLA.md) before a contribution can be merged.

The rules for working in the repository, for people and for coding agents, are
in [CLAUDE.md](CLAUDE.md), which [AGENTS.md](AGENTS.md) points to. How the
README is laid out is in [docs/readme-guide.md](docs/readme-guide.md). Progress
is in [docs/STATUS.md](docs/STATUS.md).

Before you open a pull request, run the checks CI runs:

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features --workspace
```

Work is picked from [docs/plan.md](docs/plan.md), and design choices are
recorded in [docs/decisions.md](docs/decisions.md). Dependencies must be under
a licence that `deny.toml` allows, and the kernel aims to have almost none.
