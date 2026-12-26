# Milestone: hot reload

This is the prompt for the hot reload milestone. It follows the roadmap entry "Hot reload: save and restore hooks, schema versions, precompiled plugin cache" and the hot reload section of [plugins](../design/plugins.md).

---

You are a senior Rust engineer. You build the hot reload milestone of orewyn, on top of the parallel regions milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts in `docs/milestones/` first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: an admin replaces a WebAssembly plugin file while the instance runs. Between two ticks the instance swaps in the new code. Plugin memory state carries over through save and restore hooks, components carry over with no plugin code, and component layouts that change are migrated. Connected players notice nothing, and no tick is missed. A reload that cannot succeed changes nothing. Plugins compile once and start from a precompiled cache.

Project context:

- The instance plugins milestone built the plugin host at instance scope, with manifests, the dependency graph, contracts, data access, time limits and traps. A trapped copy restarts with empty memory; that milestone left restore to this milestone.
- The world plugins milestone added world scope, the event pipeline milestone the event pipeline and load-time conflict reports, the benchmark tool milestone the benchmark tool, the growth-curve gate and deterministic replay, and the parallel regions milestone region scope, parallel ticks, and the merge and split hooks.
- The design says: the host holds state and plugins hold code. One serialisation system does three tasks: save, shard migration and hot reload. This milestone builds that system for save and hot reload; shard migration uses it after the stable release.
- The success metric for hot reload in the stable release is "no missed tick".

## Settled questions

The owner delegated these questions on 2026-12-20, and each recommended option was taken. Record each one in its ADR. Ask before you change one.

| Question | Answer |
|---|---|
| What starts a reload? | The instance polls `plugins.dir` and the config file. A `reload` command waits for the console in the operations milestone. |
| How fresh is the state after a trap? | The host saves each copy every 100 ticks (`save-interval-ticks`), and a new copy restores the last good save. |
| Does plugin state survive a restart? | No. This milestone keeps state in memory. Saving to disk comes with world saves in the overworld milestone, through the same serialisation. |
| Can a reload lower a component schema version? | No. There are no down-migrations, so the host refuses the reload. |
| How does the precompiled cache avoid `unsafe`? | Use Wasmtime's own compilation cache. If it fails the cache tests, stop and ask the owner. |
| Do toggle changes in the config apply live? | Yes. A toggle, permission or scope change is a reload set like a changed file. Native foundations still need a restart. |

## Scope

In scope:

- Reload of WebAssembly plugins while the instance runs: changed, added and removed packages, and toggle, permission and scope changes in the config.
- The reload sequence of the design, between ticks, for every copy of a plugin at every scope.
- Save and restore hooks in a WIT contract. Periodic saves, and restore after a trap.
- Component schema versions, layout checks and migrations.
- Re-resolution of the dependency graph, contracts, event fields and conflicts for each reload, with refusal and rollback.
- A precompiled plugin cache, used at start and at reload.
- Reload in deterministic replay and in the benchmark gate.

Out of scope:

- Reload of native foundations. They update with a restart, as the design says.
- Plugin state and components saved to disk across restarts. That comes with world saves in the overworld milestone, on the same serialisation. `ponytail:` in-memory snapshots only.
- A console or RCON `reload` command (the operations milestone). This milestone reloads when files change.
- Down-migrations: a reload to a lower component schema version is refused.
- Shard migration (after the stable release), and component migration of saved world data (the overworld milestone).
- The SDK side of hooks and migrations beyond the guest bindings that the test plugins need (the Rust SDK milestone).

## Reload sequence

The design gives five steps. This milestone builds them as follows.

Before the tick boundary, off the tick thread:

1. The instance finds changes. It polls `plugins.dir` and the config file once per `plugin-reload.poll-ms`. `ponytail:` polling, upgrade to file system events or the console command of the operations milestone if polling costs too much. Changes seen within `plugin-reload.debounce-ms` of each other form one reload set.
2. The host reads the new manifests and checks the whole reload set against the live plugins: the dependency graph, contract versions, permissions, scopes, event fields and conflicts, component versions and migrations. Any failure refuses the whole set. Nothing changes.
3. The host compiles the new packages (through the cache) and makes the new copies, linked but not started.

At the tick boundary, on the tick thread, after the current tick completes:

4. For each plugin in the set, in plugin-ID order: call the save hook on each old copy, run component migrations, call the restore hook on each new copy.
5. If every step succeeds, swap: the new copies and migrated columns go live, the old copies are dropped. The next tick uses the new code.

If any step in 4 fails (an error result, a trap, the hard deadline, a state over its limit), the host drops the new copies and the migrated columns. The old copies and the old components stay live. The log names the plugin, the step and the reason. The host does not retry the same files; a new change to them starts a new reload set.

Rules:

- A reload set is atomic: all of its plugins change, or none.
- Step 4 has a budget, `plugin-reload.budget-ms`, default 25 (half a tick, like the hard deadline). Over budget, the set rolls back with a log that names the slowest step.
- Each hook call also has the usual soft and hard deadlines.
- Contract calls, events and bus messages queued for a plugin in the set reach the new copy at the next tick. Nothing queued is lost or delivered twice.
- Handles stay valid across a reload, because the host owns them. A handle to an entity removed since the save returns an error.
- A change to a native foundation, or a toggle of one, is not applied while running. The log says that it applies at the next start.
- A scope change in the config is a reload of that plugin (see Plugin state).
- A removed package, or a plugin disabled in the config, is a reload set that only removes. Its hard dependents are disabled in the same set; optional dependents see "unavailable".
- The reload is an input to deterministic replay: the recording stores the tick and the hash of each package in the set. A replay gives the same world.

Config:

```toml
[plugins]
dir = "plugins"
cache-dir = "cache/plugins"

[plugin-reload]
enabled = true
poll-ms = 1000
debounce-ms = 500
budget-ms = 25
save-interval-ticks = 100
state-max-mib = 16
```

- `enabled = false` turns off file polling. The instance then loads plugins at start only.
- `state-max-mib` limits the bytes one copy's save hook can return.
- The config is refused if `budget-ms` is not under 50 or `save-interval-ticks` is 0.

## Plugin state

A new host contract, `orewyn:lifecycle`, in `wit/`. A plugin exports it if it keeps memory state. Sketch (the implementer settles the exact WIT and records it in an ADR):

```wit
package orewyn:lifecycle@0.1.0;

interface state {
  use host:types/scope.{scope-key};

  record entry {
    key: scope-key,
    bytes: list<u8>,
  }

  save: func() -> result<list<entry>, error>;
  restore: func(from-version: string, entries: list<entry>) -> result<_, error>;
}
```

- The bytes are the plugin's own format. The host stores them and never reads them.
- Each entry has a scope key: the instance, a world, or a chunk section position for region-level state. This is the "world or region key" that the design requires for private state. The ADR that the parallel regions milestone wrote on its merge and split hooks (`host:scope/region-hooks`) says how their bytes relate to these hooks. Follow it, so that one serialisation path serves both.
- `from-version` is the version of the plugin that saved the state, so the new code can read an old format.
- A plugin without the export loses its memory state at a reload and after a trap. The log says so once at load.

Routing on restore:

- Same scope: each new copy receives the entries of its own key.
- Scope change: each entry goes to the copy that owns its key. An instance copy receives all entries. A world copy receives the entries of its world and of the sections in it. A region copy receives the entries of the sections in its region. Each entry reaches exactly one copy.
- An instance-key entry cannot go to a world or region copy. A scope change that would drop such an entry is refused, with a reason.

Periodic saves and traps:

- The host calls the save hook of each copy every `save-interval-ticks`, at a tick boundary, and keeps the last good result. A failed periodic save logs and keeps the previous one.
- After a trap, the host makes a new copy and calls its restore hook with the last good save, as the design says. A restore that fails counts as a trap toward `traps-before-disable`.
- `ponytail:` periodic saves run on the tick thread. Move them to a pool job if the benchmark shows a cost.

## Component schema versions and migrations

- Each component type that a plugin defines has a schema version, a positive integer, in its manifest. Host components have versions fixed in the binary.
- The host keeps a hash of each component's layout. A reload that changes a layout without a higher version is refused.
- A reader declares the version it reads. A reload that changes the version of a component that another enabled plugin reads is refused unless the reader is in the same reload set and declares the new version. This matches the contract rule: compatible dependents first.
- A reload to a lower version is refused.
- A component type that the new version no longer defines is refused unless the new manifest lists it as dropped. A component that another enabled plugin reads cannot be dropped.

Migrations:

- A version change needs a migration. The new plugin exports `orewyn:lifecycle/migrate`, and its manifest lists the versions it migrates from. A reload from a live version that is not listed is refused before step 4.
- The host packs the old rows into columns, as data access does, and calls `migrate(component, from-version, columns)`. The plugin returns columns in the new layout, for the same entities in the same order. The host checks the row count and the layout, then stores the result for the swap.
- Migrations run on copies of the columns. The live components do not change until the swap.
- `ponytail:` one call for all rows of a component. Split large migrations into batches across ticks if the benchmark shows that one call breaks the budget.

## Contracts, events and permissions on reload

The checks of the instance plugins and event pipeline milestones run again for the plugin set that the reload would make:

- The host refuses a reload that breaks a contract that dependents use: a removed `provides`, a major version that a dependent does not accept, or an exclusive contract with two providers. The error names the contract and the dependents.
- A minor or patch version change of a provider keeps its dependents linked. They do not reload.
- A missing contract, a version conflict or a cycle refuses the set.
- New event fields that conflict with another plugin in the same band refuse the set, with the conflict report of the event pipeline milestone.
- A permission that the admin has not approved refuses the set, with the missing approvals named. Approving it in the config is itself a change that starts a new reload set.
- Every refusal leaves the instance exactly as it was.

## Precompiled plugin cache

- The host compiles each package once and caches the machine code in `plugins.cache-dir`. Start and reload use the cache when the package bytes, the Wasmtime version and the engine config match.
- Compilation runs off the tick thread, so a slow compile never delays a tick.
- Use Wasmtime's own compilation cache if it supports components in the pinned version. orewyn keeps `#![forbid(unsafe_code)]`. Wasmtime's `Component::deserialize` is `unsafe`; if the built-in cache does not meet the tests below, stop and ask the owner. Options are a small, audited module that allows `unsafe` with a reason, or no cache.
- A corrupt, stale or unreadable cache entry is ignored: the host compiles again, logs it, and continues.
- An unwritable cache directory logs a warning, and the instance runs without the cache.
- The guide states that the cache directory holds native code and must be writable only by the instance's user.

## Crates and layout

No new crates. The work goes into existing crates:

| Crate | Work |
|---|---|
| `orewyn-plugin` | Manifest fields (component versions, readers' versions, migrations, dropped components), reload-set checks |
| `orewyn-kernel` | Layout hashes, column copies for migrations, the swap at the tick boundary, routing of state entries |
| `orewyn-host` | Change polling, the cache, the reload sequence, hook calls, rollback, periodic saves |
| `orewyn-contracts`, `orewyn-guest` | Generated code for `orewyn:lifecycle` |
| `orewyn-config` | `[plugin-reload]` and `plugins.cache-dir` |

If the work needs a new crate, ask the owner first. A new dependency (for example a file watcher) follows [ADR-0008](../adr/ADR-0008-dependencies.md).

Test plugins: each test plugin that reloads has two or more versions, as separate crates under `test/plugins/<name>/v1`, `v2`, and so on. `cargo xtask plugins` builds all of them.

Deterministic checks (add to `cargo xtask check`, not to `AGENTS.md` text):

- Contracts and guest bindings for `orewyn:lifecycle` are up to date.
- Every test plugin version builds.
- Each test plugin pair that changes a component layout also raises its schema version (read both manifests).

## Testing

Integration tests assert what a client or an admin observes: the status response, the player list, a disconnect, a log line, a refused reload. A test replaces files in `plugins.dir` or edits the config while the instance runs, with short `poll-ms` and `debounce-ms`. The status ping of the instance plugins milestone stays the main window.

Integration tests:

- Code swap: plugin v1 sets the MOTD to "v1". Replace it with v2; the next ping shows "v2". A joined player stays connected through the reload.
- State carries over: v1 counts pings and shows the count. After three pings, reload to v2, which shows "v2 frame N". The next ping shows "v2 frame 4", not 1.
- No save hook: a plugin without `orewyn:lifecycle` reloads; its count restarts at 1, and the log says that it has no state hooks.
- Components carry over: plugin A writes `a:greeting` on each player; B shows it in the MOTD. Reload A to a version with the same layout; B shows the same greetings with no migration.
- Migration: A v1 stores `a:greeting` as one field; A v2 splits it into two at schema version 2 with a migration. After the reload, B (also at v2, in the same set) shows the migrated values for every player.
- Version refusals, each refused with a reason that names the plugin and component, and the status unchanged: a layout change without a version bump, a version bump without a migration from the live version, a lower version, a reader that still declares the old version, a dropped component that another plugin reads.
- Contract reload: the provider of `test:greeter/api` reloads with a minor version; its dependent keeps calling it with no reload of its own. A major version that the dependent does not accept is refused. The same major version with a compatible dependent in the same set succeeds.
- Graph and conflict refusals on reload: a missing contract, a cycle, an event field conflict and an unapproved permission each leave the old plugins running and log the message of the instance plugins or event pipeline milestone.
- Rollback: a restore hook that returns an error, a restore that traps, a migration that loops past the hard deadline, and a set over `budget-ms` each leave the old copy and the old components live. The status shows the old behaviour.
- Atomic set: two packages change together and one fails its checks; neither changes.
- Add and remove: a new package in `plugins.dir` loads without a restart. A removed package unloads; its hard dependents disable and optional dependents show their fallback.
- Toggles: disabling a parent in the config removes its children's decisions; enabling it brings them back, with their last saved state.
- Trap restore: a plugin counts pings and traps on a set ping. The next ping shows the count from the last periodic save, not 1. A restore that traps counts toward the disable limit.
- Handles: a plugin keeps a player handle in its saved state and shows that player's name after a reload. After the player leaves, the plugin gets an error for that handle and shows its fallback.
- Queued work: status events queued during the reload are answered by the new copy, once each.
- Scope change: with the two-world setup of the world plugins tests, change a plugin from instance to world scope and back. Each world's copy shows the state of its own world. A change that would drop an instance-key entry is refused.
- Native foundation: a toggle change to a native foundation is not applied and the log says it needs a restart.
- No missed tick: under the benchmark load of the benchmark tool milestone, a reload with state and a migration at the benchmark sizes below keeps every tick within its period. Use the tick timing that the benchmark tool records.
- Cache: the first start fills the cache; the second start compiles nothing (log line), so it starts faster; the test asserts the log line, not the time. A changed package never runs stale code. A corrupt cache entry is recompiled and the plugin behaves as before. An unwritable cache directory logs a warning and the instance starts.
- Replay: a recorded session that includes a reload replays to the same world and the same status responses.

Property tests:

- State routing: for any set of keyed entries and any scope change that is allowed, each entry reaches exactly one copy.
- Reload-set checks do not depend on the order in which the changed files are found.
- A refused or rolled-back reload leaves the observable state (status response, components read by a test plugin) equal to the state before it.

Fuzz tests:

- The new manifest fields (versions, migrations, dropped components). No panic.
- Restore input routing with random entries and keys. No panic.

Benchmarks (record the numbers; add the curves to the growth gate of the benchmark tool milestone):

- Reload pause (step 4) against saved state size: 1 KiB, 1 MiB, 16 MiB. Linear.
- Migration cost against rows: 1, 100, 10,000. Linear.
- Start time with 10 plugins, cold cache and warm cache.
- Cost of a periodic save for each plugin copy.

Manual check: with a real vanilla client connected and the example status plugin rotating its MOTD, replace the plugin with a changed build. The client stays connected and the server list shows the new MOTD with the frame count carried over.

## Docs and decisions

- Update `docs/design/plugins.md` (hot reload, trap recovery), `data-model.md` (component versions, migrations) and `operations.md` (versioning) where this milestone makes them real.
- Update `docs/guides/plugins.md`: replace a plugin live, what refuses a reload, how to read the log, the cache directory.
- New config keys appear in `docs/reference/config.md` through `cargo xtask docs`.
- An ADR for each decision. At least: the reload trigger and reload sets, the `orewyn:lifecycle` contract and state entries, routing on scope change, periodic saves for trap recovery, component versions and the reader rule, migrations on column copies, rollback and the budget, the precompiled cache and `unsafe`, reload in replay.
- Update crate READMEs where the public API changes.

## Acceptance criteria

This milestone is done when all of these are true. Status after the implementation (details in the milestone report): `[x]` done, `[~]` done with a stated gap.

- [~] `cargo xtask check` passes, with the new deterministic checks. The layout/version pair check is a test (`a_layout_change_without_a_higher_version_is_refused`), because the test manifests live in the tests.
- [x] With no file changes, behaviour is as in the parallel regions milestone.
- [x] A changed, added or removed WebAssembly package applies between two ticks with no restart. A joined player stays connected.
- [~] Save and restore hooks carry memory state over a reload, at instance and world scope, and across a change between them (kernel tests with fake copies). Region scope: not supported yet.
- [x] After a trap, a new copy restores the last periodic save.
- [x] Components carry over with no plugin code. Layout changes need a higher schema version and a migration; the host refuses the rest with a reason.
- [x] A reload that breaks a contract, a component reader, the graph, an event field rule or a permission is refused. A failed reload rolls back. Either way, the instance is exactly as before.
- [x] Native foundations do not reload, and the log says so.
- [~] No tick is missed during a reload at the benchmark sizes. Tested with 1 MiB of state; a state near 16 MiB pauses 29 ms, over the default `budget-ms`, so it is rolled back.
- [x] The precompiled cache speeds up start, never runs stale code, and survives a corrupt or unwritable cache. orewyn has no `unsafe` code, or the owner approved an exception.
- [x] A replay that includes a reload gives the same world.
- [x] Docs, guides, reference and ADRs are updated as listed.
- [~] Benchmark numbers are recorded in the report and in [performance](../design/performance.md). The new curves are not in the growth gate yet.

## How to work and report

Work in this order. Make each step work end to end before the next. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`.

1. ADRs for the reload sequence, the lifecycle contract and component versions.
2. The precompiled cache at start, with its tests. This answers the `unsafe` question early.
3. Change polling and reload sets. A code swap with no state, with rollback on link failure.
4. `orewyn:lifecycle` in WIT, generated code, save and restore on reload. Then periodic saves and restore after a trap.
5. Reload-set checks: graph, contracts, permissions, event fields.
6. Component versions, layout hashes, migrations.
7. Scope changes and state routing.
8. Replay, the budget and the no-missed-tick test, benchmarks.
9. The rest of the tests, fuzz targets, docs.

Ask before you change the scope, the acceptance criteria, the crate layout or the reload sequence. If ponytail challenges a requirement, record the challenge in the report and keep the requirement.

At the end, report: what works with test results; each acceptance criterion done or not; each change from this prompt with its reason; problems, failed approaches and open questions; the benchmark numbers.
