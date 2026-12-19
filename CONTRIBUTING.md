# Contributing to Loam

Thank you for helping Loam grow.

## Before you start

- Read [docs/design/principles.md](docs/design/principles.md). It lists the principles and engineering rules every change follows.
- Look at the current milestone in [docs/milestones/](docs/milestones/).
- For agent sessions, [AGENTS.md](AGENTS.md) is the entry point.

## Making a change

1. Create a branch from `main`.
2. Make the change. Packet changes go into `schema/java/`, followed by `cargo xtask codegen`. Never edit generated code.
3. Update the docs in the same commit when behaviour changes. Record decisions as ADRs in `docs/adr/`.
4. Run the checks:

   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo nextest run --workspace
   cargo xtask codegen --check
   cargo xtask docs --check
   cargo deny check
   ```

5. Write commit messages as [Conventional Commits](https://www.conventionalcommits.org/), for example `feat(edge): send keep-alives`. Each commit builds and passes the tests.
6. Open a pull request against `main`.

## Vanilla data

`data/vanilla/` holds data from Minecraft, owned by Mojang. It is not covered by the MIT licence and is never committed. Create it with `cargo xtask extract-data` (Java 25+ and network needed) before you run the instance or the full test suite.
