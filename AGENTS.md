# Agent instructions for Loam

Loam is a modular Minecraft server platform in Rust. Design: [docs/design/](docs/design/). Terms: [docs/glossary.md](docs/glossary.md); write "cluster" or "instance", not "server". Milestone 0.0.1 is in [docs/milestones/0.0.1.md](docs/milestones/0.0.1.md). This file is the single source of agent rules; other files link here.

## Start of each session

Run `/ponytail ultra` and `/caveman ultra`. Both are set to ultra by default in `.claude/settings.json`. Caveman applies to chat replies only: write code, comments, commit messages, pull requests and docs in normal English. When ponytail challenges a requirement of a milestone prompt, record the challenge in the report and keep the requirement unless the owner approves dropping it. Every shortcut carries a `ponytail:` comment that names its upgrade path.

## Project map

| Path | What it is |
|---|---|
| `crates/loam-protocol` | Primitive types, NBT, text, generated packet codecs |
| `crates/loam-net` | Listener, framing, compression, encryption |
| `crates/loam-auth` | Mojang session check |
| `crates/loam-edge` | Java connection state machine |
| `crates/loam-config` | Config file and defaults |
| `crates/loam-server` | The binary; integration tests in `tests/` |
| `crates/loam-testclient` | Client on the generated codecs |
| `xtask` | `codegen`, `extract-data`, `docs` |
| `schema/java` | Packet schema, the source of truth for packets |
| `data/vanilla` | Mojang data, not in git: create it with `cargo xtask extract-data` |
| `fuzz` | cargo-fuzz targets |
| `docs` | Design, ADRs, milestones, guides, generated reference ([index](docs/README.md)) |

## Commands

| Task | Command |
|---|---|
| Build | `cargo build --workspace` |
| Test | `cargo nextest run --workspace` (or `cargo test --workspace`) |
| Lint | `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` |
| Codegen | `cargo xtask codegen` (CI: `cargo xtask codegen --check`) |
| Docs reference | `cargo xtask docs` (CI: `cargo xtask docs --check`) |
| Extract vanilla data | `cargo xtask extract-data` (needs Java 25+ and network; run it once before the tests) |
| Fuzz | `cargo +nightly fuzz run <target>` in `fuzz/` |
| Licences, advisories | `cargo deny check` |
| Run the server | `cargo run -p loam-server -- --config loam.toml` |

## Rules

- Principles and engineering rules: [docs/design/principles.md](docs/design/principles.md). Read it before you write code.
- Never write a packet codec by hand. Change `schema/java/`, then run `cargo xtask codegen`.
- Never edit `crates/loam-protocol/src/generated/` or `docs/reference/` by hand. Never commit Mojang data ([ADR 0012](docs/adr/0012-vanilla-data-not-committed.md)).
- Only `loam-protocol` and `loam-edge` know Java packet types ([ADR 0006](docs/adr/0006-one-protocol-variant-behind-the-edge.md)).
- Conventional commits. Each commit builds and passes the tests.
- Ask the owner before you change scope, acceptance criteria, the workspace layout or the schema approach.
- Fail fast: if an approach does not work, stop, report the evidence and propose options.

## Definition of done

1. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and the tests pass.
2. `cargo xtask codegen --check` and `cargo xtask docs --check` pass.
3. Behaviour changes have an integration test that asserts what a client observes.
4. Docs change in the same commit as the behaviour.
5. Each decision has an ADR.

## Where documents go

| Kind | Place |
|---|---|
| Design, one topic per file | `docs/design/` |
| Decisions | `docs/adr/NNNN-title.md` from [the template](docs/adr/0000-template.md) |
| Milestone prompts | `docs/milestones/` |
| Human guides (build, run, configure) | `docs/guides/` |
| Generated reference | `docs/reference/` (via `cargo xtask docs`) |
| Terms | `docs/glossary.md` |
| Crate purpose and API | `crates/<crate>/README.md` |
| Schema format | `schema/README.md` |
