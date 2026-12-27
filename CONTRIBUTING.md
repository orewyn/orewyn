# Contributing to orewyn

Thank you for helping orewyn grow.

## Before you start

- Read [docs/design/principles.md](docs/design/principles.md). It lists the principles and engineering rules every change follows. [docs/design/coding-standards.md](docs/design/coding-standards.md) lists the coding rules and the check behind each.
- Look at the current milestone in [docs/milestones/](docs/milestones/).
- For agent sessions, [AGENTS.md](AGENTS.md) is the entry point.

## Making a change

1. Run `cargo xtask check --changed --fast`. It installs the git hooks, which run the fast checks of what you changed before each commit.
2. Make the change. Packet changes go into `schema/java/`, followed by `cargo xtask codegen`. Never edit generated code.
3. Update the docs in the same commit when behaviour changes. Record decisions as ADRs in `docs/adr/`; [the rules](docs/adr/README.md) make them immutable.
4. No hook and no merge runs tests: they run on main after the merge. Run the tests you wrote first, by name: `cargo nextest run -p orewyn --all-features --test it <new test>` (`--lib` for a unit test). GitHub Actions also checks a pull request from a branch of this repository; one from a fork is checked after a maintainer has read it ([guide](docs/guides/github-actions.md)). Tests need the vanilla data below and [cargo-nextest](https://nexte.st) (`cargo install cargo-nextest --locked`).
5. Write commit messages as [Conventional Commits](https://www.conventionalcommits.org/), for example `feat(edge): send keep-alives`. A `fix:` commit must include a regression test that fails without the fix.
6. Open a pull request and squash merge it with `cargo xtask merge <number>`. The command builds `xtask` as it will be on main and refuses a merge that breaks it. It also refuses a pull request whose files hold merge conflict markers. A failing full check on main does not hold it ([ADR-0243](docs/adr/ADR-0243-a-failing-main-does-not-pause-merges.md)).

## Vanilla data

`data/vanilla/` holds data from Minecraft, owned by Mojang. It is never committed. Create it with `cargo xtask extract-data` (Java 25+ and network needed) before you run the instance or the full test suite. [The guide](docs/guides/vanilla-data.md) says what it writes.

## Issues

Open an issue from a template in [.github/ISSUE_TEMPLATE/](.github/ISSUE_TEMPLATE/). The template sets the issue type and the change label, and the label says what the change means for the next version.

| Template | Type | Label | Version |
|---|---|---|---|
| Feature | Task | `feature` | Minor |
| Bug | Bug | `fix` | Patch |
| Performance | Task | `performance` | Patch |
| Security | Task | `security` | Patch |
| Docs | Task | `docs` | None |
| Internal | Task | `internal` | None |
| Decision | Decision | | |

- An issue carries exactly one of these labels and the milestone that names the goal it serves. A milestone never names a version.
- Add `breaking` to a pull request when a user must change something to upgrade. An issue takes it only when the break is the point of the issue.
- A Decision holds a question that stops work. Mark the issues that wait for it as blocked by it.
