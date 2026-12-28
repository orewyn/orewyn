# Agent instructions for orewyn

orewyn is a modular Minecraft server platform in Rust. The name is written "orewyn", in lower case everywhere, also at the start of a sentence ([coding standards](docs/design/coding-standards.md#the-name)). orewyn never depends on cooper ([boundary](https://github.com/orewyn/cooper/blob/main/docs/design/boundary.md)). Design: [docs/design/](docs/design/). Terms: [docs/glossary.md](docs/glossary.md); write "cluster" or "instance", not "server". This file is the single source of agent rules; other files link here.

## Start of each session

Run `/ponytail ultra` and `/caveman ultra`. Both are set to ultra by default in `.claude/settings.json`. Caveman applies to chat replies only: write code, comments, commit messages, pull requests and docs in normal English. When ponytail challenges a requirement of a milestone prompt, record the challenge in the report and keep the requirement unless the owner approves dropping it. Every shortcut carries a `ponytail:` comment that names its upgrade path.

## Project map

| Path | What it is |
|---|---|
| `crates/orewyn-protocol` | Java types, text, generated packet codecs; `orewyn::protocol` (cargo feature `java`, [ADR-0385](docs/adr/ADR-0385-game-build.md)) |
| `crates/orewyn-net` | Listener, framing, compression, encryption; the module `auth` holds the login key exchange and the Mojang session check, the module `query` the datagrams of the Query protocol |
| `crates/orewyn-net/src/link` | The link between instances: mTLS, version handshake, framing, backpressure, cluster certificates, signed tokens |
| `crates/orewyn-edge` | Java connection state machine; `orewyn::edge` (features `instance` and `java`) |
| `crates/orewyn/src/storage` | World formats on disk: the converter; re-exports `orewyn-anvil`, `orewyn-linear`, `orewyn-polar`, `orewyn-schematic` and `orewyn-slime` |
| `crates/orewyn-storage` | What every world format uses: atomic files, zstd, JSON, whole-world files, the region container trait and the upgrade of old data |
| `crates/orewyn-random` | The random sources of Java and of the vanilla game, bit for bit: `java.util.Random`, Xoroshiro128++ and their positional factories; `orewyn::vanilla::worldgen::random` |
| `crates/orewyn-datapack` | The data packs of a world: found, ordered, filtered and read within limits |
| `crates/orewyn-registry` | The registry entries that data packs add to what clients get: their checks and limits |
| `crates/orewyn-polar` | The Polar world format |
| `crates/orewyn-schematic` | A box of a stored world as a Sponge schematic |
| `crates/orewyn-slime` | The Slime world format |
| `crates/orewyn-anvil` | The Anvil world folder of Java Edition: region files, chunk codec, players, saved data, structure templates |
| `crates/orewyn-linear` | Linear region files, a region format for the Anvil world folder |
| `crates/orewyn-config` | The config file: its keys, its defaults and the import of a vanilla server |
| `crates/orewyn` | The instance and the tools, and what has not moved to a crate of its own yet; integration tests in `tests/` |
| `crates/orewyn/src/instance` | Start, run and stop one instance; the console and the operators |
| `crates/orewyn/src/bin` | The binaries `orewyn`, `orewyn-bench`, `cargo-orewyn` and `xtask` |
| `crates/orewyn-testclient` | Client on the generated codecs; `orewyn::tools::testclient` (cargo feature `testclient`) |
| `crates/orewyn/src/tools/bench` | Benchmark tool: scenarios, swarm, growth curves, gate |
| `crates/orewyn-model` | What every other crate stands on: neutral types shared by the edge and the kernel (`model`), binary primitives and NBT (`wire`), the game version and the extraction stamp |
| `crates/orewyn-telemetry` | The names of the attributes of the log, checked by `cargo xtask check` ([telemetry](docs/design/telemetry.md)) |
| `crates/orewyn-behaviour` | The vanilla behaviours that stay in the core: `worldgen` (noise, features, jigsaw structures, biome temperature and zoom; terrain comes from plugins), `light`, `physics`, `loot`, `rules` (world rules) and `progress` (advancements and statistics) |
| `crates/orewyn/src/vanilla` | The vanilla providers that leave for plugins: `blocks`, `mobs`, `spawning`, `redstone` (circuit cases and vanilla recordings in `tests/vanilla/redstone/`); re-exports `orewyn-behaviour` |
| `crates/orewyn-shared/src/world` | The chunk model: chunk sections, paletted containers, heightmaps, light, registries, contract byte formats |
| `crates/orewyn-kernel` | Store, tick loop, queries, plugin scheduler; `orewyn::kernel` (feature `instance`). Its tests that need a vanilla provider are in `crates/orewyn/tests/it/kernel` |
| `crates/orewyn-contracts` | What is known about plugins without running them: manifest, IDs, toggles, dependency graph, log lines (`orewyn::plugin`) |
| `crates/orewyn/src/plugin/host` | Wasmtime host: load, link, isolate, time-limit; the shared database of the plugins (`db`) |
| `crates/orewyn-contracts/src/contracts` | The registry; contract traits, adapters and proxies are generated from `wit/` when the crate is built |
| `crates/orewyn-shared/src/ai` | Goal selector and brain of mobs, run by native mobs and plugins alike ([ADR-0273](docs/adr/ADR-0273-goals-and-brains-run-in-the-mob-s-own-code.md)) |
| `crates/orewyn-shared/src/guest` | Guest bindings for test plugins, one module for each world of `wit/` |
| `crates/orewyn-sdk`, `crates/orewyn-macros` | The Rust SDK for plugins (preview): `use orewyn::prelude::*` |
| `crates/orewyn/src/tools/harness` | The plugin test harness (preview): scenarios |
| `crates/orewyn/src/bin/cargo-orewyn` | `cargo orewyn new`, `build`, `test` |
| `templates` | Plugin templates for `cargo orewyn new` |
| `crates/orewyn-witgen` | The contract generator (WIT to contract code, and the bindings of a plugin with its own WIT); `orewyn::tools::witgen` |
| `crates/orewyn-codegen` | The packet codec generator (`schema/java/` to Rust), run by the build |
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
| Merge a pull request | `cargo xtask merge <number>`, right after you open every pull request that is ready, without waiting for CI: it turns on merge when ready |
| Check the workflows | `gh actions-lock --verify`, `actionlint` and `zizmor --persona pedantic .github` ([guide](docs/guides/github-actions.md#change-a-workflow)) |
| Balance the test shards | `cargo xtask test-times <run id>`, from a run of every test on GitHub ([guide](docs/guides/github-actions.md#the-shards)) |
| Build | `cargo build --workspace` |
| Run a test you wrote | `cargo nextest run -p orewyn --all-features --test it <new test>` (`--lib` for a unit test). Name the target, so that cargo builds no other test binary, and the crate of the code (`-p orewyn-telemetry`) when the test lives there ([ADR-0602](docs/adr/ADR-0602-threads-run-only-the-tests-they-wrote.md); [nextest](https://nexte.st) once: `cargo install cargo-nextest --locked`) |
| Lint | `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| Check the packet schema | `cargo xtask codegen` (the build generates the codecs, [ADR-2643](docs/adr/ADR-2643-generated-packet-codecs-are-built.md)) |
| Docs reference | `cargo xtask docs` (`--check` to verify) |
| Record reference chunks | `cargo xtask reference-chunks --accept-eula`, for each `--dimension`, and once with `--entities` (after `extract-data`; the full `cargo xtask check` fails without them and without the reference upgrades, and takes `--quick` for every set; [guide](docs/guides/reference-chunks.md#what-the-full-check-needs)) |
| Lock files outside the workspace | `cargo xtask sync-locks` (after a change to `Cargo.lock`; `cargo xtask check` says when) |
| Check that vanilla opens a world with plugin values (by hand, accepts the EULA) | `OREWYN_VANILLA_JAVA=<Java 25> cargo nextest run -p orewyn vanilla_opens_a_world_with_values` (after `extract-data` and `plugins`) |
| Record reference upgrades | `cargo xtask reference-upgrades --accept-eula` (after `extract-data`; for the upgrade parity tests) |
| Extract vanilla data | `cargo xtask extract-data` (needs Java 25+ and network; run it once before the tests) |
| Record vanilla `locate poi` answers | `cargo xtask locate-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn/tests/locate/cases.json`) |
| Record vanilla selector and `execute` answers | `cargo xtask selector-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn/tests/selectors/cases.json`) |
| Record vanilla Query answers | `cargo xtask query-record --accept-eula` (after `extract-data`; after a change to `crates/orewyn/tests/query/cases.json`) |
| Record vanilla traffic | `cargo xtask capture --accept-eula` (after `extract-data`; for the capture tests) |
| Fuzz (by hand) | `cargo xtask fuzz [--seconds N] [targets...]` (needs nightly and cargo-fuzz; [test/fuzz/README.md](test/fuzz/README.md)) |
| Licences, advisories (by hand) | `.github/scripts/deny.sh`: `cargo deny` over each lock file |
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

Most rules are enforced by `cargo xtask check` and the git hooks ([ADR-0013](docs/adr/ADR-0013-pre-commit-checks-instead-of-ci.md), [ADR-0114](docs/adr/ADR-0114-hooks-install-themselves.md)): formatting, clippy (`pedantic` and the lints of the [coding standards](docs/design/coding-standards.md), no unwrap/expect/panic, at most 80 lines and a complexity of 20 per function), no copied block of 12 lines, no `pub` item or dependency that nothing uses, the same lints in every crate, dependencies stated only in the workspace, generated code and reference docs up to date, at most 250 lines per hand-written Rust file, conventional commit subjects, and a test in every `fix:` commit.


- A change to the SDK, `cargo-orewyn`, the templates, the manifest, WIT contracts or the SDK guides updates the affected skills in the same commit. `cargo xtask skills` names them.
- A log line has a constant message and attributes from the registry; read [docs/design/telemetry.md](docs/design/telemetry.md) before you add a log line, a metric or a span.
- Principles and engineering rules: [docs/design/principles.md](docs/design/principles.md). Coding standards, with the check behind each rule: [docs/design/coding-standards.md](docs/design/coding-standards.md). Read both before you write code.
- Security standards, with the threat model and the check behind each rule: [docs/design/security.md](docs/design/security.md). A change that adds a packet handler, a host import, a file reader, a listener, a queue or a config key answers its six questions, and a default that weakens security needs an ADR.
- An ADR on main is immutable: never edit, rename or delete one, write a new ADR that links it ([rules](docs/adr/README.md), [ADR-0605](docs/adr/ADR-0605-adrs-are-immutable.md)). `cargo xtask check` refuses it.
- An `#[allow]` needs `reason = "..."`. A new lint goes into `[workspace.lints]` of the root `Cargo.toml` and into the coding standards in the same commit; a crate never states its own lint table ([ADR-0097](docs/adr/ADR-0097-coding-standards-and-their-guardrails.md)).
- Never write a packet codec by hand. Change `schema/java/`; the build generates the codecs.
- Never commit anything generated from `wit/` or `schema/java/`: the build does it ([ADR-2599](docs/adr/ADR-2599-generated-contract-code-is-built.md), [ADR-2643](docs/adr/ADR-2643-generated-packet-codecs-are-built.md)).
- Never edit `docs/reference/` by hand. Never commit Mojang data ([ADR-0011](docs/adr/ADR-0011-vanilla-data-not-committed.md)).
- Only `orewyn::protocol` and `orewyn::edge` know Java packet types ([ADR-0005](docs/adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).
- A dependency is stated in `[workspace.dependencies]`; a crate takes it with `workspace = true`.
- A flaky test is a bug: fix it. Never skip, ignore or weaken a test to make a check pass.
- A new integration test is a module in `tests/it/` of its crate, never a file of its own at the top of `tests/` ([ADR-0189](docs/adr/ADR-0189-the-check-runs-its-tests-with-nextest.md)).
- Keep files short: split modules early, nest them by topic, and share code through a module or crate instead of copying it.
- Each concern is a crate `orewyn-<concern>` with nested modules, which `orewyn` re-exports ([ADR-0693](docs/adr/ADR-0693-a-crate-for-each-concern.md)). A new crate needs a row in `crates/orewyn/src/bin/xtask/layering/rules/crates.rs`. Put a new module in the crate of its concern. How to move one: [Crates](docs/design/coding-standards.md#crates).
- Fix a bug only after a regression test that fails because of it ([ADR-0016](docs/adr/ADR-0016-regression-test-before-fix.md)).
- Conventional commits on a branch, then a pull request, squash merged by the merge queue with `cargo xtask merge`. Each commit passes `cargo xtask check --changed --fast`, which the pre-commit hook runs. No hook runs tests. GitHub Actions runs the lints and every test that the change can break on each pull request, and the lints and every test in the merge queue; both `Result` checks must pass ([ADR-2654](docs/adr/ADR-2654-a-pull-request-runs-what-it-can-break-and-the-queue-every-test.md), [guide](docs/guides/github-actions.md#the-merge-queue)). The thread that watches main runs the full check. Run only the tests you wrote in this change, by name: never the tests of the files you changed, the full check, the workspace or a whole crate ([ADR-0602](docs/adr/ADR-0602-threads-run-only-the-tests-they-wrote.md)). A change to documentation or templates alone needs no local checks. Never use `--no-verify`.
- A merge conflict in generated files (`docs/reference/`): do not merge it by hand. Keep either side, then run the generator again (`cargo xtask docs`).
- orewyn and fallow do not overlap. Survival and vanilla gameplay behaviour belongs in [fallow](https://github.com/orewyn/fallow). orewyn gives plugins the capabilities (SDK, hooks, protocol) to provide it and does not implement it itself ([ADR-0745](docs/adr/ADR-0745-plugins-run-looms-and-cartography-tables.md)). Never add to orewyn a behaviour that fallow provides or could provide, also when the client fixes what it does. Check this before you build anything in orewyn that looks like gameplay behaviour; if it is unclear, open a Decision issue first.
- Ask the owner before you change scope, acceptance criteria, the workspace layout or the schema approach.
- A pull request whose work is not finished is a draft. CI runs only on a ready one, so mark it ready when the work is done.
- Fail fast: if an approach does not work, stop, report the evidence and propose options.

## Definition of done

1. `cargo xtask check --changed --fast` passes, and the merge queue has merged the pull request.
2. Behaviour changes have an integration test that asserts what a client observes.
3. Docs change in the same commit as the behaviour.
4. Each decision has an ADR.
5. Skills match the change (`cargo xtask skills` passes).

## Merging and main

One thread watches main; every other thread checks only what it changed ([ADR-0197](docs/adr/ADR-0197-check-what-changed-and-watch-main.md)). Only tests, behaviour checks and static checks make main red. Benchmarks never do: the performance goal is measured by hand ([ADR-0208](docs/adr/ADR-0208-performance-does-not-block-merges.md)).

- The watching thread runs `OREWYN_FULL_CHECK=1 cargo xtask check` on the latest `origin/main`, and again when main has moved. It runs nothing older than the latest main.
- When it fails, open a Bug issue that says what fails and at which commit, and have another thread fix it.
- A pull request whose `Result` check fails because of main, on itself or in the queue, waits for the fix. Others merge as usual ([ADR-0775](docs/adr/ADR-0775-pull-requests-merge-through-a-merge-queue.md)).

## Template

This repository follows a template with [copier](https://copier.readthedocs.io/) ([ADR-0226](docs/adr/ADR-0226-follow-the-orewyn-template.md)). A change that every orewyn Rust repository should have goes into the template, then comes here with `copier update`, run with a clean working tree; `.copier-answers.yml` records the template and its version, and is never edited by hand. Where this repository is stricter or more specific than the template, its own text and code stay.

## Where documents go

| Kind | Place |
|---|---|
| Design, one topic per file | `docs/design/` |
| Background: problem, domain, constraints, research | `docs/context/` |
| Decisions, immutable once on main ([rules](docs/adr/README.md)) | `docs/adr/ADR-NNNN-title.md` from [the template](docs/adr/.TEMPLATE.md), with the number of the issue that the pull request closes |
| Milestone prompts | `docs/milestones/` |
| Human guides (build, run, configure) | `docs/guides/` |
| How to report a flaw | `SECURITY.md` |
| Issue templates, one for each kind of change | `.github/ISSUE_TEMPLATE/` ([how to open an issue](CONTRIBUTING.md#issues)) |
| Generated reference | `docs/reference/` (via `cargo xtask docs`) |
| Terms | `docs/glossary.md` |
| Crate purpose and API | `crates/<crate>/README.md` |
| Schema format | `schema/README.md` |
