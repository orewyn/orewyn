# Milestone: rust sdk

This is the prompt for the Rust SDK milestone. It follows the roadmap entry "Rust SDK preview: templates, documentation, scope test harness". A seed tray is where a gardener starts seedlings before they go into the soil: the SDK is where a developer starts a plugin before an admin installs it.

---

You are a senior Rust engineer. You build the Rust SDK milestone of orewyn, on top of the hot reload milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a Rust developer who has never seen orewyn makes, tests and installs a first plugin in under one hour. They start from a template, read one guide, write a handler, and run the plugin's own integration tests at every scope it declares. The scope test harness tells them when a scope declaration is wrong, before an admin finds out.

Project context:

- The earlier milestones are done: the edge, the plugin host at instance, world and region scope, the event pipeline with decision kinds, bands and merge rules, the benchmark tool with deterministic replay, parallel ticks, and hot reload with save and restore hooks.
- Guest bindings exist since the instance plugins milestone (`orewyn-guest`), but only for first-party test plugins. They are generated from WIT and are not an API that a third party should write against.
- The design's success metric for the stable release: "Time for a new developer to make a first plugin with the Rust SDK: under 1 hour". This milestone is the first time it can be measured.
- The design's scope rule: "The SDK test harness runs a scenario at instance scope and at each declared scope. Different results mean that the declaration is wrong."
- This is a preview. The API can change in every release until the API freeze. Say so on the first line of every SDK doc.

## Scope

In scope:

- `orewyn-sdk`: the guest SDK for WebAssembly plugins in Rust, on top of the generated guest bindings.
- `orewyn-sdk-macros`: the `#[orewyn::plugin]` attribute and the handler attributes.
- `orewyn-sdk-test`: the test harness, with the scope comparison, for each plugin's own integration tests.
- `cargo-orewyn`: a cargo subcommand with `new`, `build` and `test`.
- Plugin-defined contracts: a plugin ships its own WIT, and the SDK generates its guest bindings with the platform's contract generator.
- Templates: three starting points, each with passing tests.
- Documentation: a getting-started guide, concept guides, rustdoc for every public item, and a generated contract and event reference.

Out of scope:

- Publishing crates to crates.io. This milestone uses git or path dependencies. Ask the owner before any publish: it cannot be undone.
- The Java SDK (the Java SDK milestone) and SDKs for other languages.
- A plugin repository and signing (after the stable release).
- API stability. The freeze is the API freeze milestone.
- Native foundations written by third parties. The SDK builds WebAssembly components only.
- New events, contracts or host services. The SDK wraps what the earlier milestones built. If a template needs something the host lacks, ask the owner; do not add it to the host quietly.
- IDE plugins, a web playground, video tutorials.

## The SDK (`orewyn-sdk`)

The SDK is a thin, typed layer over the generated guest bindings. It adds no behaviour the host does not have. Every call still goes through the host.

What a plugin writes:

```rust
use orewyn::prelude::*;

#[orewyn::plugin]
struct Greeter {
    pings: u32,
}

impl Greeter {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, ev: &StatusPing) -> Decisions<StatusPing> {
        self.pings += 1;
        Decisions::new().set_motd(text!("Ping number {}", self.pings))
    }
}
```

API areas, each one module with a rustdoc example:

| Module | What it wraps |
|---|---|
| `plugin` | The plugin type, start, scope context (scope, world or region key), scope changes |
| `events` | Typed event inputs and decision builders for each kind the field allows (Allow, Cancel, Override, Set, Modify), from the WIT merge rules |
| `contracts` | Typed calls to contracts in the manifest; every call returns `Result` |
| `components` | Typed, zero-copy slices over query columns; write columns; component type definitions |
| `commands` | The command buffer: raise events, log, and what else the host offers |
| `messages` | The host message bus: send to a copy by world or region key; receive at the tick boundary |
| `hooks` | Save, restore, merge and split hooks, as traits with default "no hook" behaviour |
| `random` | The seeded generator for each entity or chunk (world seed, ID, tick) |
| `text` | Text components and the `text!` macro |

Rules:

- The SDK exposes host handles, never raw IDs. A handle type cannot be built by the plugin.
- Decision builders allow only the kinds that the field's merge rule permits. A Cancel on a field with no Veto rule is a compile error, not a run-time error.
- The SDK does not let a plugin start threads, read the clock or open sockets: it offers no such API, and the template's `clippy.toml` disallows `std::thread`, `std::time::SystemTime`, `std::time::Instant`, `std::net` and `HashMap` / `HashSet` iteration types.
- Tick and time come from the context, never from the system.
- The manifest is `orewyn.toml` next to `Cargo.toml`. `#[orewyn::plugin]` embeds it in the `orewyn:manifest` custom section at build time, and fails the build when the manifest does not parse, when a handler names an event the manifest does not subscribe to, or when the code calls a contract the manifest does not require. `ponytail:` checks that need type information can move to `cargo orewyn build` if the macro cannot see enough.
- One crate can hold many plugins, as the design permits: one `#[orewyn::plugin]` and one `[[plugin]]` manifest table for each.
- `orewyn-sdk` depends on `orewyn-guest` and on no host crate. The existing check proves it.
- `#![forbid(unsafe_code)]` holds in plugin crates. If the custom section needs `#[unsafe(link_section)]`, it lives in `orewyn-sdk`, behind a safe macro, with a comment that gives the reason.

## Plugin-defined contracts

A plugin can define a contract in its own namespace and provide it, as in the design's `acme:economy/api` example.

- The plugin's WIT lives in its own `wit/` folder.
- `cargo orewyn build` runs the platform's contract generator on it and writes the guest bindings into `target/`, not into the source tree. The plugin's code uses them through `orewyn::contract!("acme:economy/api@2.1")`.
- A consumer plugin depends on the contract, not on the provider plugin: it gets the WIT through a path or git dependency in `orewyn.toml`, never through the provider's Rust crate.
- The generator rules of the instance plugins milestone apply to plugin WIT too: every function returns a `result`; arguments use host handles; plugins export no resources.

The contract generator lives in `xtask` since the instance plugins milestone. `cargo-orewyn` needs it as a library. Move it into a crate `orewyn-witgen` that both use. (Layout change: see Crates and layout.)

## The command (`cargo-orewyn`)

| Command | What it does |
|---|---|
| `cargo orewyn new <name> [--template extension\|contract\|scoped]` | Copies a template, sets the plugin ID and crate name, and prints the next three commands |
| `cargo orewyn build [--release]` | Generates contract bindings, builds for `wasm32-wasip2`, checks the manifest against the component's imports and exports, and writes one package file into `target/orewyn/` |
| `cargo orewyn test` | Builds the package, then runs `cargo test` with the harness pointed at it |

Rules:

- `cargo orewyn` adds nothing that `cargo` already does. Each command prints the cargo command it runs.
- `cargo orewyn build` fails fast, with the file and the line, on a manifest error, a missing `wasm32-wasip2` target (with the `rustup` line that fixes it), or a component that imports an interface its permissions do not grant.
- No network access, except what cargo does to fetch dependencies.

## The test harness (`orewyn-sdk-test`)

The harness runs a real core with real plugins in one process, as the testing design requires. It is not a mock of the host. Simulated players use the neutral methods of `orewyn-testclient` and the named behaviours of `orewyn-bench` (from the benchmark tool milestone), through the real protocol.

What a plugin's test looks like:

```rust
use orewyn::tools::harness::prelude::*;

#[test]
fn every_world_counts_its_own_kills() {
    Scenario::new()
        .seed(42)
        .plugin_under_test()
        .worlds(["arena-1", "arena-2"])
        .player("alice", "arena-1")
        .player("bob", "arena-2")
        .ticks(200)
        .at_every_declared_scope()
        .assert(|world| {
            world.observe::<Scoreboard>("arena-1").expect_line("alice", 0);
        });
}
```

Scenario:

- Inputs only: seed, worlds, players and their scripted actions (the behaviour patterns of the benchmark tool milestone), other plugins and their config, tick count, and when to reload.
- Fixed seed and fixed tick count. A run is deterministic.
- `.plugin_under_test()` loads the package that `cargo orewyn build` wrote. Other plugins load by path or by ID from the first-party set.

Observations:

- A test asserts only what a player or another plugin can observe: what a simulated client sees (in neutral model types, never Java packets), event results, contract call results, shared component values, messages to players.
- The harness records every observation of a run into an ordered observation log, sorted by tick, then by a stable key. Internal state, call order inside a tick and timing are not in the log.

Scope comparison:

- `.at_every_declared_scope()` runs the scenario at instance scope, then at each scope in the manifest's `[scaling] safe` list.
- At region scope, the harness places the scenario's players so that it has at least two regions, then moves them so that one merge and one split happen during the run. It uses only the config of the parallel regions milestone (`merge-buffer-sections`, a short `split-delay-ticks`), never a host hook that only tests have.
- The harness compares the observation logs. If they differ, the test fails with: the scope that differs, the first tick and observation that differ, the value at instance scope and the value at the other scope, and the path of a saved replay for each run.
- A declaration that the host would refuse fails before the run, with the host's reason.
- Different results mean that the declaration is wrong. The message says so in those words and links the scopes guide.

Reload check:

- `.reload_at(tick)` reloads the plugin under test between ticks, through the path of the hot reload milestone. With it, the harness also compares the log of a run with the reload against the log of a run without it. A difference names the save or restore hook, and the first observation that differs.

Failure and replay:

- A failed test saves a replay exactly as the benchmark tool does: the `OREWRPL1` format from the kernel's recorder, at `target/replays/<test name>.orewynrpl`. `cargo orewyn test --replay <file>` runs it with the same headless runner as `cargo xtask replay`, so a plugin developer needs no checkout of orewyn, and it fails the same way.
- Plugin time limits and memory quotas apply as in a real instance. A trap fails the test with the plugin's trap message, unless the test expects it.

## Templates

Templates live in `templates/`, outside the workspace. Each one builds, passes its own tests at every scope it declares, and stays under the repository's file limits.

| Template | Shows | Declares |
|---|---|---|
| `extension` | One event handler with a Set decision, one shared component, one query. The smallest useful plugin. | Instance scope |
| `contract` | A workspace with two plugins: one defines and provides `example:greeter/api` in WIT, the other requires it and handles "unavailable". | Instance scope |
| `scoped` | World and region safety: state keyed by world or region, the message bus, merge and split hooks, save and restore hooks. | `safe = ["region"]` |

Each template has:

- A `README.md`: what it shows, the three commands to build, test and install it.
- An `orewyn.toml` with comments on each key.
- At least one harness test, with `.at_every_declared_scope()` in the `scoped` template.
- A `clippy.toml` with the disallowed types above.

The repository also keeps one broken example for the harness's own tests: `templates/tests/wrong-scope`, which declares world-safe but counts across worlds in memory. It is not a template that `cargo orewyn new` offers.

## Documentation

The first line of each SDK page: "Preview: this API can still change."

Guides, in `docs/guides/sdk/`:

| Page | Content |
|---|---|
| `getting-started.md` | Install the toolchain and `cargo-orewyn`, `cargo orewyn new`, write a handler, test it, install it in an instance. The one-hour path. |
| `concepts.md` | Plugin, foundation, extension, ID, manifest, permissions, roles. Links to the glossary, no copies. |
| `events.md` | Decide, resolve, apply, react from the plugin's side. Which decisions each merge rule allows. Bands. |
| `contracts.md` | Calling a contract, defining one in WIT, versions, exclusive and shared. |
| `data.md` | Queries, columns, write columns, write grants, the command buffer. |
| `scopes.md` | Instance, world, region; what "world-safe" and "region-safe" mean in code; the message bus; merge and split hooks; how to read a harness scope failure. |
| `reload.md` | Save and restore hooks, component schema versions and migrations. |
| `testing.md` | Scenarios, observations, scope comparison, reload check, replays. |
| `limits.md` | Deadlines, memory quotas, traps, determinism rules for plugin code. |

Reference:

- rustdoc for `orewyn-sdk`, `orewyn-sdk-test` and `orewyn-sdk-macros`, with `#![deny(missing_docs)]` and one runnable example for each module.
- `cargo xtask docs` also writes `docs/reference/contracts.md` and `docs/reference/events.md` from `wit/`: each host contract and event, each field with its type, merge rule, allowed decision kinds and timeout result.

Rules:

- The design docs stay the source of truth for how the host behaves. SDK guides link to them and do not repeat them.
- Every Rust code block in `docs/guides/sdk/` compiles. A check extracts and builds them (see Deterministic checks).

## Decisions on the planning questions

The owner delegated these to the planner on 2026-12-20. Each answer stands unless the owner changes it.

1. Layout: the owner approved the crates and paths in Crates and layout on 2026-12-20.
2. `cargo-orewyn` stays a separate command. Without it, a plugin with its own WIT contract needs a build script that runs the contract generator, and a developer has to learn the `wasm32-wasip2` build, the package step and the harness wiring before the first plugin. One command with three subcommands keeps the getting-started guide short, which is the milestone's goal. It adds nothing that cargo already does and prints each cargo command it runs, so a developer can drop it later.
3. No publish to crates.io in this milestone. Plugins depend on the SDK crates through git dependencies on the orewyn repository, pinned by `rev`. The guide and the templates show this. Publishing waits for the API freeze or an earlier decision by the owner, because a published version cannot be taken back.
4. Earlier milestones: this prompt uses what the earlier milestone prompts specify, with their names. The message bus is `host:bus` (world plugins), merge and split hooks are `host:scope/region-hooks` (parallel regions), the replay format and runner come from the benchmark tool milestone, and save and restore hooks from the hot reload milestone. The parallel regions prompt defers the WebAssembly job API to the overworld milestone, so the SDK has no `jobs` module yet; it comes with the job API. If one of those milestones ships something different, the SDK wraps what shipped, and the report records the change.

## Crates and layout

New crates and paths. This is a workspace layout change. The owner approved it on 2026-12-20. Record the approval in an ADR.

| Crate or path | Purpose | Must not depend on |
|---|---|---|
| `crates/orewyn-sdk` | Guest SDK over `orewyn-guest` | every host crate |
| `crates/orewyn-macros` | `#[orewyn::plugin]`, handler attributes, `text!`, `contract!` | every host crate |
| `crates/orewyn/src/tools/harness` | The harness: a real core in one process, simulated players, scope comparison | `orewyn-protocol` as a direct dependency (it observes through neutral types; Java packets stay inside `orewyn-testclient`, as for `orewyn-bench`) |
| `crates/orewyn/src/tools/witgen` | The contract generator, moved out of `xtask` | every runtime crate |
| `crates/orewyn/src/bin/cargo-orewyn` | The cargo subcommand | `orewyn-protocol`, Wasmtime |
| `templates/` | The three templates and the broken example, outside the workspace | |
| `docs/guides/sdk/` | The guides above | |

The crate `orewyn` that plugins depend on is `orewyn-sdk`, renamed in its `Cargo.toml` (`package.name = "orewyn-sdk"`, `lib.name = "orewyn"`), so plugin code reads `use orewyn::prelude::*`.

## Deterministic checks

Add these to `cargo xtask check` (not `--fast` where noted), not to `AGENTS.md` text:

- `orewyn-sdk`, `orewyn-sdk-macros` and every template depend on no host crate (read `cargo metadata`).
- `orewyn-sdk-test` has no direct dependency on `orewyn-protocol`.
- Each template builds with `cargo orewyn build` and passes `cargo orewyn test` (not `--fast`).
- `cargo orewyn new` with each template, into a temporary folder, gives a crate that builds and passes its tests (not `--fast`).
- The broken example fails its scope test with a message that contains "the declaration is wrong" (not `--fast`).
- Every Rust code block in `docs/guides/sdk/` compiles.
- Every public item in the SDK crates has docs (the compiler's `missing_docs`), and every module has a runnable example.
- `docs/reference/contracts.md` and `events.md` are up to date.
- Every SDK guide starts with the preview line.

## Testing

Integration tests (most) assert what a developer, a player or an admin observes.

`cargo-orewyn`:

- `new` with each template, then `build`, then `test`: all pass.
- `build` with a manifest error, a missing target and an ungranted import: each fails with the file, the reason and the fix.
- The package from `build` loads in a real instance from `plugins.dir`; a test client sees its effect (for the `extension` template: the MOTD it sets).

SDK:

- Each module's behaviour through a test plugin: an event decision reaches the client; a contract call returns its result and an error when the provider traps; a query slice holds the expected rows in entity-ID order; a write without a grant is refused; a message arrives at the next tick boundary.
- Compile-fail tests (with `trybuild`): a Cancel on a field without a Veto rule; a handler for an event the manifest does not subscribe to; a call to a contract the manifest does not require; a plugin that builds a handle itself.
- Plugin-defined contracts: the `contract` template's consumer calls its provider; with the provider disabled, the consumer's fallback shows.

Harness:

- A correct plugin passes at instance, world and region scope.
- The broken example fails, and the message names the scope, the first differing tick and observation, both values and both replay paths.
- A region-safe plugin with in-memory state and no merge or split hooks fails at region scope.
- A plugin whose restore hook drops a field fails the reload check, and the message names the hook.
- The same scenario run twice gives the same observation log.
- A saved replay fails again in the same way.
- A plugin that loops forever fails its test with the trap message, within the hard deadline.

Property tests:

- Observation log comparison: two logs with the same observations in a different order inside one tick compare equal; any changed observation compares different.
- Decision builders: for any field and merge rule, the builder accepts exactly the kinds the rule permits.

Benchmarks (record the numbers; there is no target yet):

- Cost of an empty handler through the SDK against the raw guest bindings. The SDK should add close to nothing.
- Column slice access through the SDK against raw bindings, at 1, 100 and 10,000 rows. The curve must be linear.
- Size of each template's release package.
- Time of `cargo orewyn build` and `cargo orewyn test` for each template, cold and warm.

Manual check, the success metric: a Rust developer who has not worked on orewyn follows `getting-started.md` from a clean machine to a plugin that changes the MOTD in a real vanilla client, with its tests passing. Record the time and each place they got stuck. Under one hour passes. Fix the docs or the tool for each place they got stuck, and record each fix.

## Docs and decisions

- Update `docs/design/plugins.md` (SDKs) and `docs/design/testing.md` (the SDK test harness) where this milestone makes a part real.
- Update `docs/design/roadmap.md` to link this prompt.
- Add the new terms (template, scenario, observation log, scope comparison) to `docs/glossary.md`.
- Crate READMEs for each new crate.
- An ADR for each decision. At least: the crate layout and the `orewyn` crate name, the manifest file and how it is embedded, `cargo-orewyn` and its three commands, moving the contract generator into `orewyn-witgen`, plugin-defined contracts and where their bindings go, the observation log and what it excludes, how the harness forces regions, merges and splits, the template set, and the preview status of the API.

## Acceptance criteria

This milestone is done when all of these are true:

- [ ] `cargo xtask check` passes, with the new deterministic checks.
- [ ] `cargo orewyn new`, `build` and `test` work for each of the three templates.
- [ ] A package from `cargo orewyn build` loads in a real instance, and a client sees its effect.
- [ ] The SDK covers events, contracts, components, commands, messages, hooks, random and text, each with a runnable example.
- [ ] Compile-fail tests prove that wrong decision kinds, unsubscribed events, undeclared contracts and hand-made handles do not compile.
- [ ] A plugin can define, provide and consume its own WIT contract.
- [ ] The harness runs a scenario at instance scope and at each declared scope, and a wrong declaration fails with the specified message.
- [ ] The harness reload check catches a broken restore hook.
- [ ] A failed harness test saves a replay that fails again in the same way.
- [ ] The SDK guides, rustdoc and generated contract and event reference exist, and every code block compiles.
- [ ] The manual check passes: a new developer makes a first plugin in under one hour. The time is recorded.
- [ ] Only `orewyn-protocol` and `orewyn-edge` know Java packet types; the SDK crates and templates depend on no host crate; the checks prove both.
- [ ] Docs, ADRs and the glossary are updated as listed.
- [ ] Benchmark numbers are recorded in the report.

## How to work and report

Work in this order. Make each step work end to end before the next. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`.

1. ADRs for the layout (approved by the owner), and empty crates with READMEs and the dependency checks.
2. Move the contract generator into `orewyn-witgen`. Output from the earlier milestones is unchanged (`cargo xtask contracts --check` passes).
3. `orewyn-sdk` and `orewyn-sdk-macros`: plugin, events, text. Port one first-party test plugin to the SDK; its tests still pass.
4. The rest of the SDK modules, with compile-fail tests.
5. `cargo-orewyn`: `build`, then `new` with the `extension` template.
6. The harness: scenarios and observations at instance scope, then the scope comparison, then the reload check and replays.
7. The `contract` and `scoped` templates, plugin-defined contracts, the broken example.
8. Guides, rustdoc examples, the generated reference, the code block check.
9. The rest of the tests, benchmarks, then the manual one-hour check.

Ask before you change the scope, the acceptance criteria, the crate layout above, or the host's behaviour. The SDK wraps the host; if the SDK needs a host change, stop and report it. If ponytail challenges a requirement, record the challenge in the report and keep the requirement.

At the end, report: what works with test results; each acceptance criterion done or not; each change from this prompt with its reason; problems, failed approaches and open questions; the benchmark numbers; the time and the stuck points of the manual check.
