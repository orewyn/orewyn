# Agent instructions for orewyn

orewyn is a modular Minecraft server platform in Rust. The name is written "orewyn", in lower case everywhere, also at the start of a sentence ([coding standards](docs/design/coding-standards.md#the-name)). orewyn never depends on cooper ([boundary](https://github.com/orewyn/cooper/blob/main/docs/design/boundary.md)). Design: [docs/design/](docs/design/). Terms: [docs/glossary.md](docs/glossary.md); write "cluster" or "instance", not "server". This file is the single source of agent rules; other files link here.

## Start of each session

Run `/ponytail ultra` and `/caveman ultra`. Both are set to ultra by default in `.claude/settings.json`. Caveman applies to chat replies only: write code, comments, commit messages, pull requests and docs in normal English. When ponytail challenges a requirement of a milestone prompt, record the challenge in the report and keep the requirement unless the owner approves dropping it. Every shortcut carries a `ponytail:` comment that names its upgrade path.

## Project map

| Path | What it is |
|---|---|
| `crates/orewyn/src/protocol` | Java types, text, generated packet codecs (cargo feature `java`, [ADR i0550](docs/adr/i0550-game-build.md)) |
| `crates/orewyn/src/wire` | Binary primitives and NBT, shared by storage and the codecs |
| `crates/orewyn/src/net` | Listener, framing, compression, encryption; the module `auth` holds the login key exchange and the Mojang session check, the module `query` the datagrams of the Query protocol |
| `crates/orewyn/src/net/link` | The link between instances: mTLS, version handshake, framing, backpressure, cluster certificates, signed tokens |
| `crates/orewyn/src/edge` | Java connection state machine |
| `crates/orewyn/src/storage` | World formats on disk: Anvil region files (module `anvil`), Slime, Polar, the converter, and the upgrade of old world data (module `upgrade`) |
| `crates/orewyn/src/config` | Config file and defaults |
| `crates/orewyn` | The instance and the tools, one crate ([ADR i0313](docs/adr/i0313-four-crates.md)); integration tests in `tests/` |
| `crates/orewyn/src/instance` | Start, run and stop one instance; the console and the operators |
| `crates/orewyn/src/bin` | The binaries `orewyn`, `orewyn-bench`, `cargo-orewyn` and `xtask` |
| `crates/orewyn/src/tools/testclient` | Client on the generated codecs |
| `crates/orewyn/src/tools/bench` | Benchmark tool: scenarios, swarm, growth curves, gate |
| `crates/orewyn/src/model` | Neutral types shared by the edge and the kernel |
| `crates/orewyn/src/telemetry` | The names of the attributes of the log, checked by `cargo xtask check` ([telemetry](docs/design/telemetry.md)) |
| `crates/orewyn/src/vanilla` | The first-party vanilla providers, one module each: `worldgen` (Java-exact random sources, noise, features, jigsaw structures, biome temperature and zoom; terrain comes from plugins), `light`, `blocks`, `physics`, `redstone` (circuit cases and vanilla recordings in `tests/redstone/`), `loot`, `rules` (world rules) and `progress` (advancements and statistics) |
| `crates/orewyn-shared/src/world` | The chunk model: chunk sections, paletted containers, heightmaps, light, registries, contract byte formats |
| `crates/orewyn/src/kernel` | Store, tick loop, queries, plugin scheduler |
| `crates/orewyn/src/plugin` | Manifest, IDs, toggles, dependency graph |
| `crates/orewyn/src/plugin/host` | Wasmtime host: load, link, isolate, time-limit; the shared database of the plugins (`db`) |
| `crates/orewyn/src/plugin/contracts` | Generated contract traits, adapters, proxies; the registry |
| `crates/orewyn-shared/src/ai` | Goal selector and brain of mobs, run by native mobs and plugins alike ([ADR i0205](docs/adr/i0205-goals-and-brains-run-in-the-mob-s-own-code.md)) |
| `crates/orewyn-shared/src/guest` | Generated guest bindings for test plugins |
| `crates/orewyn-sdk`, `crates/orewyn-macros` | The Rust SDK for plugins (preview): `use orewyn::prelude::*` |
| `crates/orewyn/src/tools/harness` | The plugin test harness (preview): scenarios |
| `crates/orewyn/src/bin/cargo-orewyn` | `cargo orewyn new`, `build`, `test` |
| `templates` | Plugin templates for `cargo orewyn new` |
| `crates/orewyn/src/tools/witgen` | The contract generator (WIT to contract code and guest bindings) |
| `wit` | Contract sources (WIT), the source of truth for contracts |
| `bench` | Scenarios, behaviours, instance configs, expected curves |
| `test/plugins` | Test plugins, outside the workspace |
| `crates/orewyn/src/bin/xtask` | `codegen`, `extract-data`, `docs`, `check` |
| `schema/java` | Packet schema, the source of truth for packets |
| `data/vanilla` | Mojang data, not in git: create it with `cargo xtask extract-data` |
| `test/fuzz` | cargo-fuzz targets |
| `skills` | The agent skills for building plugins; `.claude/skills/` and `.agent/skills/` hold one symlink for each |
| `docs` | Design, ADRs, milestones, guides, generated reference ([index](docs/README.md)) |

## Commands

| Task | Command |
|---|---|
| Set up hooks | Nothing to do: any `cargo xtask check` and each agent session install them (`cargo xtask install-hooks` by hand) |
| Lint what you changed | `cargo xtask check --changed --fast`: lints and static checks, no tests; the pre-commit hook runs it |
| All checks | `OREWYN_FULL_CHECK=1 cargo xtask check`, run on the latest main by one thread and by no other ([below](#merging-and-main)) |
| Merge a pull request | `cargo xtask merge <number>` |
| Check the workflows | `gh actions-lock --verify`, `actionlint` and `zizmor --persona pedantic .github` ([guide](docs/guides/github-actions.md#change-a-workflow)) |
| Build | `cargo build --workspace` |
| Run a test you wrote | `cargo nextest run -p orewyn --all-features --test it <new test>` (`--lib` for a unit test). Name the target, so that cargo builds no other test binary ([ADR i1762](docs/adr/i1762-threads-run-only-the-tests-they-wrote.md); [nextest](https://nexte.st) once: `cargo install cargo-nextest --locked`) |
| Lint | `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Codegen | `cargo xtask codegen` (`--check` to verify) |
| Docs reference | `cargo xtask docs` (`--check` to verify) |
| Record reference chunks | `cargo xtask reference-chunks --accept-eula`, for each `--dimension`, and once with `--entities` (after `extract-data`; the full `cargo xtask check` fails without them and without the reference upgrades, and takes `--quick` for every set; [guide](docs/guides/reference-chunks.md#what-the-full-check-needs)) |
| Lock files of the plugin crates | `cargo xtask sync-locks` (after a change to `Cargo.lock`; `cargo xtask check` says when) |
| Check with the real client | `cargo xtask client-check --accept-eula --java <Java 25>` ([guide](docs/guides/client-check.md); needs Xvfb, a Vulkan driver and network) |
| Screenshot a running instance with the real client | `cargo xtask screenshot --accept-eula --java <Java 25>` ([guide](docs/guides/screenshot.md)) |
| Check that vanilla opens a world with plugin values (by hand, accepts the EULA) | `OREWYN_VANILLA_JAVA=<Java 25> cargo nextest run -p orewyn vanilla_opens_a_world_with_values` (after `extract-data` and `plugins`) |
| Record reference upgrades | `cargo xtask reference-upgrades --accept-eula` (after `extract-data`; for the upgrade parity tests) |
| Extract vanilla data | `cargo xtask extract-data` (needs Java 25+ and network; run it once before the tests) |
| Fetch the Slime tool | `cargo xtask slime-tool` (needs Java 25+ and network; the Slime tests against the tool, and the full check, need it) |
| Record vanilla redstone and block cases | `cargo xtask behaviour-record --accept-eula` (after `extract-data`; after a change to a case in `crates/orewyn/tests/vanilla/redstone/cases` or `tests/blocks/cases`) |
| Record vanilla lightning cases | `cargo xtask lightning-record --accept-eula` (after `extract-data`; after a change to a case in `crates/orewyn/tests/vanilla/lightning/cases`) |
| Record vanilla item components | `cargo xtask components-record` (after `extract-data`; after a change to a case in `crates/orewyn/tests/edge/components/cases.txt`) |
| Record vanilla melee fights | `cargo xtask combat-record --accept-eula` (after `extract-data`; after a change to a case in `crates/orewyn/tests/vanilla/combat/cases`) |
| Record vanilla anvil results | `cargo xtask anvil-record --accept-eula` (after `extract-data`; after a change to a case in `crates/orewyn/tests/vanilla/anvil/cases`) |
| Record vanilla hunger, eating and healing | `cargo xtask food-record --accept-eula` (after `extract-data`; after a change to a case in `crates/orewyn/tests/vanilla/food/cases`) |
| Record vanilla falling blocks | `cargo xtask falling-record --accept-eula` (after `extract-data`; after a change to a case in `crates/orewyn/tests/falling/cases`) |
| Record vanilla `locate poi` answers | `cargo xtask locate-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn/tests/locate/cases.json`) |
| Record vanilla selector and `execute` answers | `cargo xtask selector-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn/tests/selectors/cases.json`) |
| Record vanilla Query answers | `cargo xtask query-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn/tests/query/cases.json`) |
| Record vanilla paths | `cargo xtask path-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn/tests/path/cases.json`) |
| Record vanilla goals and brains | `cargo xtask ai-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn-shared/tests/ai/cases.json`) |
| Record vanilla movement | `cargo xtask movement-record --accept-eula --dir <folder>` (after `extract-data`; after a change to a case in `crates/orewyn/tests/movement/cases`, or in a plugin's own cases folder) |
| Record vanilla traffic | `cargo xtask capture --accept-eula` (after `extract-data`; for the capture tests) |
| Fuzz (by hand) | `cargo xtask fuzz [--seconds N] [targets...]` (needs nightly and cargo-fuzz; [test/fuzz/README.md](test/fuzz/README.md)) |
| Licences, advisories (by hand) | `cargo deny check` |
| Benchmarks (by hand) | `cargo bench -p orewyn -p orewyn` |
| Mutants, coverage (by hand) | `cargo mutants -p orewyn`, `cargo llvm-cov nextest --workspace` |
| Benchmarks: gate, full suite (by hand) | `cargo xtask bench --gate` checks the growth curves and codecs, `cargo xtask bench [--accept]` runs every scenario; no check or merge depends on either ([guide](docs/guides/benchmarks.md)) |
| Compare with the vanilla server | `cargo xtask compare --accept-eula` (after `extract-data`; [guide](docs/guides/benchmarks.md#compare-with-the-vanilla-server)) |
| Replay a recording | `cargo xtask replay <file> [--config orewyn.toml] [--full]` ([guide](docs/guides/replay.md)); a failed integration test writes one to `target/replays/` |
| Templates build and pass their tests | `cargo xtask templates` (part of `cargo xtask check` without `--fast`; with `--changed`, after a change to the plugin author's surface) |
| Skills drift check | `cargo xtask skills`; `--accept <name>` after you read a skill against a change |
| Skill evaluation (by hand) | `cargo xtask skill-eval list`, `setup`, `check` ([guide](docs/guides/sdk/skills.md)) |
| Run the server | `cargo run -p orewyn -- --config orewyn.toml` |

## Rules

Most rules are enforced by `cargo xtask check` and the git hooks ([ADR 0014](docs/adr/0014-pre-commit-checks-instead-of-ci.md), [ADR 0147](docs/adr/0147-hooks-install-themselves.md)): formatting, clippy (`pedantic` and the lints of the [coding standards](docs/design/coding-standards.md), no unwrap/expect/panic, at most 80 lines and a complexity of 20 per function), no copied block of 12 lines, no `pub` item or dependency that nothing uses, the same lints in every crate, dependencies stated only in the workspace, generated code and reference docs up to date, at most 250 lines per hand-written Rust file, conventional commit subjects, and a test in every `fix:` commit.


- A change to the SDK, `cargo-orewyn`, the templates, the manifest, WIT contracts or the SDK guides updates the affected skills in the same commit. `cargo xtask skills` names them.
- A log line has a constant message and attributes from the registry; read [docs/design/telemetry.md](docs/design/telemetry.md) before you add a log line, a metric or a span.
- Principles and engineering rules: [docs/design/principles.md](docs/design/principles.md). Coding standards, with the check behind each rule: [docs/design/coding-standards.md](docs/design/coding-standards.md). Read both before you write code.
- Security standards, with the threat model and the check behind each rule: [docs/design/security.md](docs/design/security.md). A change that adds a packet handler, a host import, a file reader, a listener, a queue or a config key answers its six questions, and a default that weakens security needs an ADR.
- An ADR on main is immutable: never edit, rename or delete one, write a new ADR that links it ([rules](docs/adr/README.md), [ADR i1816](docs/adr/i1816-adrs-are-immutable.md)). `cargo xtask check` refuses it.
- An `#[allow]` needs `reason = "..."`. A new lint goes into `[workspace.lints]` of the root `Cargo.toml` and into the coding standards in the same commit; a crate never states its own lint table ([ADR 0126](docs/adr/0126-coding-standards-and-their-guardrails.md)).
- Never write a packet codec by hand. Change `schema/java/`, then run `cargo xtask codegen`.
- Never edit `crates/orewyn/src/protocol/generated/`, `crates/orewyn/src/version.rs` or `docs/reference/` by hand. Never commit Mojang data ([ADR 0012](docs/adr/0012-vanilla-data-not-committed.md)).
- Only `orewyn::protocol` and `orewyn::edge` know Java packet types ([ADR 0006](docs/adr/0006-one-protocol-variant-behind-the-edge.md)).
- A dependency is stated in `[workspace.dependencies]`; a crate takes it with `workspace = true`.
- A flaky test is a bug: fix it. Never skip, ignore or weaken a test to make a check pass.
- A new integration test is a module in `tests/it/` of its crate, never a file of its own at the top of `tests/` ([ADR 0282](docs/adr/0282-the-check-runs-its-tests-with-nextest.md)).
- Keep files short: split modules early, nest them by topic, and share code through a module or crate instead of copying it.
- The workspace has four crates ([ADR i0313](docs/adr/i0313-four-crates.md)). A new one needs a reason that a module or a feature cannot meet: another compile target or a proc-macro. Otherwise add a module, and a row in `crates/orewyn/src/bin/xtask/layering/rules.rs` if it must stay apart from its siblings.
- Fix a bug only after a regression test that fails because of it ([ADR 0017](docs/adr/0017-regression-test-before-fix.md)).
- Conventional commits on a branch, then a pull request, squash merged with `cargo xtask merge`. Each commit passes `cargo xtask check --changed --fast`, which the pre-commit hook runs. Nothing runs tests before a push or a merge: the thread that watches main runs them ([ADR 0621](docs/adr/0621-no-tests-before-a-push.md)). Run only the tests you wrote in this change, by name: never the tests of the files you changed, the full check, the workspace or a whole crate ([ADR i1762](docs/adr/i1762-threads-run-only-the-tests-they-wrote.md)). A change to documentation or templates alone needs no checks. Never use `--no-verify`.
- A merge conflict in generated files (`crates/orewyn-shared/src/guest/generated/`, `docs/reference/`) or in the fingerprints of a `sources.toml`: do not merge it by hand. Keep either side, then run the generator again (`cargo xtask contracts`, `cargo xtask docs`, `cargo xtask skills --accept <name>`).
- Ask the owner before you change scope, acceptance criteria, the workspace layout or the schema approach.
- Fail fast: if an approach does not work, stop, report the evidence and propose options.

## Definition of done

1. `cargo xtask check --changed --fast` passes, and the pull request is merged with `cargo xtask merge`.
2. Behaviour changes have an integration test that asserts what a client observes.
3. Docs change in the same commit as the behaviour.
4. Each decision has an ADR.
5. Skills match the change (`cargo xtask skills` passes).

## Merging and main

One thread watches main; every other thread checks only what it changed ([ADR 0360](docs/adr/0360-check-what-changed-and-watch-main.md)). Only tests, behaviour checks and static checks make main red. Benchmarks never do: the performance goal is measured by hand ([ADR 0505](docs/adr/0505-performance-does-not-block-merges.md)).

- The watching thread runs `OREWYN_FULL_CHECK=1 cargo xtask check` on the latest `origin/main`, and again when main has moved. It runs nothing older than the latest main.
- When it fails, open a Bug issue that says what fails and at which commit, and have another thread fix it.
- A failing main does not pause merges ([ADR 0673](docs/adr/0673-a-failing-main-does-not-pause-merges.md)): merge as usual, and the fix follows.

## Template

This repository follows [orewyn/template](https://github.com/orewyn/template) with [copier](https://copier.readthedocs.io/) ([ADR 0620](docs/adr/0620-follow-the-orewyn-template.md)). A change that every orewyn Rust repository should have goes into the template, then comes here with `copier update`, run with a clean working tree; `.copier-answers.yml` records the version and is never edited by hand. Where this repository is stricter or more specific than the template, its own text and code stay.

## Where documents go

| Kind | Place |
|---|---|
| Design, one topic per file | `docs/design/` |
| Background: problem, domain, constraints, research | `docs/context/` |
| Decisions, immutable once on main ([rules](docs/adr/README.md)) | `docs/adr/iNNNN-title.md` from [the template](docs/adr/.TEMPLATE.md), where NNNN is the number of the issue (`i0473-title.md`); a second ADR of the same issue is `iNNNN.2-title.md` ([ADR i0473](docs/adr/i0473-adr-numbers-come-from-issues.md)) |
| Milestone prompts | `docs/milestones/` |
| Human guides (build, run, configure) | `docs/guides/` |
| How to report a flaw | `SECURITY.md` |
| Issue templates, one for each kind of change | `.github/ISSUE_TEMPLATE/` ([how to open an issue](CONTRIBUTING.md#issues)) |
| Generated reference | `docs/reference/` (via `cargo xtask docs`) |
| Terms | `docs/glossary.md` |
| Crate purpose and API | `crates/<crate>/README.md` |
| Schema format | `schema/README.md` |
