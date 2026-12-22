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
| `crates/loam-link` | The link between instances: mTLS, version handshake, framing, backpressure, cluster certificates, signed tokens |
| `crates/loam-edge` | Java connection state machine |
| `crates/loam-anvil` | Anvil region files (milestone 0.1.0) |
| `crates/loam-storage` | World formats other than Anvil, and the converter (0.8.x) |
| `crates/loam-upgrade` | `vanilla:upgrade`: the fixers from 1.18 to the current DataVersion (0.1.4) |
| `crates/loam-config` | Config file and defaults |
| `crates/loam-db`, `loam-db-wire` | The shared database of the plugins (SQLite, MySQL, PostgreSQL), and the bytes of its requests |
| `crates/loam-server` | The binary; integration tests in `tests/` |
| `crates/loam-testclient` | Client on the generated codecs |
| `crates/loam-bench` | Benchmark tool: scenarios, swarm, growth curves, gate |
| `crates/loam-model` | Neutral types shared by the edge and the kernel |
| `crates/loam-vanilla-gen` | `vanilla:overworld`: Java-exact random sources, noise, density functions, biomes, surface, carvers (0.1.0, in progress) |
| `crates/loam-light` | `vanilla:lighting`: initial sky and block light with vanilla's rules (0.1.0) |
| `crates/loam-blocks` | `vanilla:blocks`: placement, neighbour and support rules of blocks (0.2.1) |
| `crates/loam-physics` | `vanilla:physics`: collision of a box with vanilla's block shapes (0.2.0) |
| `crates/loam-redstone` | The parity redstone engine of `vanilla:redstone` on its own `Host` trait; circuit cases and vanilla recordings in `tests/` |
| `crates/loam-loot` | The vanilla loot table engine: contexts, conditions, functions, pools (0.5.0, in progress) |
| `crates/loam-world` | The chunk model: chunk sections, paletted containers, heightmaps, light, registries, contract byte formats |
| `crates/loam-rules` | World rules: game rules, weather, sleeping, world border (not wired into the server yet) |
| `crates/loam-progress` | Advancements and statistics: catalogue, player progress, triggers, vanilla player files (0.5.1, core only) |
| `crates/loam-kernel` | Store, tick loop, queries, plugin scheduler |
| `crates/loam-plugin` | Manifest, IDs, toggles, dependency graph |
| `crates/loam-host` | Wasmtime host: load, link, isolate, time-limit |
| `crates/loam-contracts` | Generated contract traits, adapters, proxies; the registry |
| `crates/loam-guest` | Generated guest bindings for test plugins |
| `crates/loam-sdk`, `loam-sdk-macros` | The Rust SDK for plugins (preview): `use loam::prelude::*` |
| `crates/loam-kit` | Pure plugin helpers (preview), re-exported as `loam::kit`: shapes, particle patterns, text to blocks, cooldowns |
| `crates/loam-sdk-test` | The plugin test harness (preview): scenarios, scope comparison |
| `crates/cargo-loam` | `cargo loam new`, `build`, `test` |
| `templates` | Plugin templates for `cargo loam new`; `templates/tests` holds the broken examples |
| `crates/loam-witgen` | The contract generator (WIT to contract code and guest bindings) |
| `wit` | Contract sources (WIT), the source of truth for contracts |
| `examples` | Example configurations, one directory each; `crates/loam-server/tests/examples.rs` starts them |
| `bench` | Scenarios, behaviours, instance configs, expected curves |
| `plugins` | Test and example plugins, outside the workspace |
| `plugins/anticheat` | The first-party anti-cheat: `gate`, `client` and `movement`, each its own SDK crate |
| `xtask` | `codegen`, `extract-data`, `docs` |
| `schema/java` | Packet schema, the source of truth for packets |
| `data/vanilla` | Mojang data, not in git: create it with `cargo xtask extract-data` |
| `fuzz` | cargo-fuzz targets |
| `skills` | The agent skills for building plugins; `.claude/skills/` and `.agent/skills/` hold one symlink for each |
| `docs` | Design, ADRs, milestones, guides, generated reference ([index](docs/README.md)) |

## Commands

| Task | Command |
|---|---|
| Set up hooks | Nothing to do: any `cargo xtask check` and each agent session install them (`cargo xtask install-hooks` by hand) |
| All checks | `cargo xtask check`, run by the pre-push hook; `--fast` skips tests and the bench gate and is run by the pre-commit hook |
| Build | `cargo build --workspace` |
| Test | `cargo nextest run --workspace` (or `cargo test --workspace`) |
| Lint | `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Codegen | `cargo xtask codegen` (`--check` to verify) |
| Docs reference | `cargo xtask docs` (`--check` to verify) |
| Record reference upgrades | `cargo xtask reference-upgrades --accept-eula` (after `extract-data`; for the upgrade parity tests) |
| Extract vanilla data | `cargo xtask extract-data` (needs Java 25+ and network; run it once before the tests) |
| Record vanilla redstone | `cargo xtask behaviour-record --accept-eula` (after `extract-data`; after a change to a case in `crates/loam-redstone/tests/cases`) |
| Record vanilla traffic | `cargo xtask capture --accept-eula` (after `extract-data`; for the capture tests) |
| Fuzz (by hand) | `cargo xtask fuzz [--seconds N] [targets...]` (needs nightly and cargo-fuzz; [fuzz/README.md](fuzz/README.md)) |
| Licences, advisories (by hand) | `cargo deny check` |
| Benchmarks (by hand) | `cargo bench -p loam-protocol -p loam-net` |
| Mutants, coverage (by hand) | `cargo mutants -p loam-protocol`, `cargo llvm-cov nextest --workspace` |
| Benchmark gate, full suite | `cargo xtask check` runs the gate; `cargo xtask bench [--accept]` runs every scenario ([guide](docs/guides/benchmarks.md)) |
| Compare with the vanilla server | `cargo xtask compare --accept-eula` (after `extract-data`; [guide](docs/guides/benchmarks.md#compare-with-the-vanilla-server)) |
| Replay a recording | `cargo xtask replay <file> [--config loam.toml] [--full]` ([guide](docs/guides/replay.md)); a failed integration test writes one to `target/replays/` |
| Templates build and pass their tests | `cargo xtask templates` (part of `cargo xtask check` without `--fast`) |
| Skills drift check | `cargo xtask skills`; `--accept <name>` after you read a skill against a change |
| Skill evaluation (by hand) | `cargo xtask skill-eval list`, `setup`, `check` ([guide](docs/guides/sdk/skills.md)) |
| Run the server | `cargo run -p loam-server -- --config loam.toml` |

## Rules

Most rules are enforced by `cargo xtask check` and the git hooks ([ADR 0014](docs/adr/0014-pre-commit-checks-instead-of-ci.md), [ADR 0147](docs/adr/0147-hooks-install-themselves.md)): formatting, clippy (`pedantic` and the lints of the [coding standards](docs/design/coding-standards.md), no unwrap/expect/panic, at most 80 lines per function), the same lints in every crate, generated code and reference docs up to date, at most 250 lines per hand-written Rust file, conventional commit subjects, and a test in every `fix:` commit.


- A change to the SDK, `cargo-loam`, the templates, the manifest, WIT contracts or the SDK guides updates the affected skills in the same commit. `cargo xtask skills` names them.
- Principles and engineering rules: [docs/design/principles.md](docs/design/principles.md). Coding standards, with the check behind each rule: [docs/design/coding-standards.md](docs/design/coding-standards.md). Read both before you write code.
- Security standards, with the threat model and the check behind each rule: [docs/design/security.md](docs/design/security.md). A change that adds a packet handler, a host import, a file reader, a listener, a queue or a config key answers its six questions, and a default that weakens security needs an ADR.
- An `#[allow]` needs `reason = "..."`. A new lint goes into `[workspace.lints]` of the root `Cargo.toml` and into the coding standards in the same commit; a crate never states its own lint table ([ADR 0126](docs/adr/0126-coding-standards-and-their-guardrails.md)).
- Never write a packet codec by hand. Change `schema/java/`, then run `cargo xtask codegen`.
- Never edit `crates/loam-protocol/src/generated/` or `docs/reference/` by hand. Never commit Mojang data ([ADR 0012](docs/adr/0012-vanilla-data-not-committed.md)).
- Only `loam-protocol` and `loam-edge` know Java packet types ([ADR 0006](docs/adr/0006-one-protocol-variant-behind-the-edge.md)).
- Keep files short: split modules early, nest them by topic, and share code through a module or crate instead of copying it.
- Fix a bug only after a regression test that fails because of it ([ADR 0017](docs/adr/0017-regression-test-before-fix.md)).
- Conventional commits, pushed to `main`. Each commit passes `cargo xtask check --fast` and each push passes `cargo xtask check`; the hooks run both. Never use `--no-verify`.
- Ask the owner before you change scope, acceptance criteria, the workspace layout or the schema approach.
- Fail fast: if an approach does not work, stop, report the evidence and propose options.

## Definition of done

1. `cargo xtask check` passes.
2. Behaviour changes have an integration test that asserts what a client observes.
3. Docs change in the same commit as the behaviour.
4. Each decision has an ADR.
5. Skills match the change (`cargo xtask skills` passes).

## Where documents go

| Kind | Place |
|---|---|
| Design, one topic per file | `docs/design/` |
| Decisions | `docs/adr/NNNN-title.md` from [the template](docs/adr/0000-template.md); take the next free number, `cargo xtask check` refuses a number used twice |
| Milestone prompts | `docs/milestones/` |
| Human guides (build, run, configure) | `docs/guides/` |
| How to report a flaw | `SECURITY.md` |
| Generated reference | `docs/reference/` (via `cargo xtask docs`) |
| Terms | `docs/glossary.md` |
| Crate purpose and API | `crates/<crate>/README.md` |
| Schema format | `schema/README.md` |
