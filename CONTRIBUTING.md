# Contributing to Loam

Thank you for helping Loam grow.

## Before you start

- Read [docs/design/principles.md](docs/design/principles.md). It lists the principles and engineering rules every change follows. [docs/design/coding-standards.md](docs/design/coding-standards.md) lists the coding rules and the check behind each.
- Look at the current milestone in [docs/milestones/](docs/milestones/).
- For agent sessions, [AGENTS.md](AGENTS.md) is the entry point.

## Making a change

1. Run `cargo xtask check` once. It installs the git hooks: the fast checks run before each commit and every check before each push.
2. Make the change. Packet changes go into `schema/java/`, followed by `cargo xtask codegen`. Never edit generated code.
3. Update the docs in the same commit when behaviour changes. Record decisions as ADRs in `docs/adr/`.
4. Run `cargo xtask check`. The pre-push hook runs it too, and needs the vanilla data below and [cargo-nextest](https://nexte.st) (`cargo install cargo-nextest --locked`).
5. Write commit messages as [Conventional Commits](https://www.conventionalcommits.org/), for example `feat(edge): send keep-alives`. A `fix:` commit must include a regression test that fails without the fix.

## Vanilla data

`data/vanilla/` holds data from Minecraft, owned by Mojang. It is not covered by the MIT licence and is never committed. Create it with `cargo xtask extract-data` (Java 25+ and network needed) before you run the instance or the full test suite.
