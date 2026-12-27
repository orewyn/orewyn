# Milestone: operations

This is the prompt for the operations milestone. It follows the roadmap entry "Operations: console, RCON, metrics, plugin profiler, backups, crash reports". Every tool hangs where the gardener can reach it.

Status: planned on 2026-12-21. In progress: the console, RCON, the metrics endpoint, crash reports, the management protocol ([ADR-0253](../adr/ADR-0253-the-management-protocol.md), [guide](../guides/operations.md#management-protocol)), the Query protocol ([ADR-0254](../adr/ADR-0254-the-query-listener.md)), the resource pack of the config ([ADR-0305](../adr/ADR-0305-the-resource-pack-of-an-instance.md)), the connection and access settings of vanilla ([ADR-0420](../adr/ADR-0420-connection-and-access-settings.md)) the plugin profiler ([ADR-0304](../adr/ADR-0304-the-plugin-profiler.md)) and the functions of data packs ([ADR-0515](../adr/ADR-0515-functions-run-from-a-stack.md), [guide](../guides/commands.md#functions)) are built. Backups of the worlds of the config, of the saved worlds of plugins, of a SQLite plugin database and of the storage of a service instance are built ([ADR-0452](../adr/ADR-0452-backups-copy-the-world-folders.md), [ADR-0454](../adr/ADR-0454-backups-hold-plugin-worlds-and-the-sqlite-database.md), [ADR-0467](../adr/ADR-0467-the-service-instance-backs-up-its-storage.md), [guide](../guides/worlds.md#back-up-and-restore)). They leave out the memory of plugins, which a restart loses too ([ADR-0475](../adr/ADR-0475-backups-hold-only-what-a-restart-keeps.md)), and MySQL and PostgreSQL databases, which have their own tools. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the operations milestone of orewyn, on top of the failover milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: an admin runs, watches, backs up and diagnoses a cluster without reading code.

Project context:

- The chat and commands milestone reads commands from standard input, which on a terminal is now a console with history and completion. Metrics go to a file (`--metrics-out`), partly behind a feature, for the benchmark tool.

## Can start

- After the failover milestone. The console, RCON, metrics and profiler of one instance can start after chat and commands.

## Scope

In scope:

- A console with history and completion. RCON with the vanilla protocol, off by default.
- The vanilla Minecraft Server Management Protocol, off by default.
- A metrics endpoint in the Prometheus format: tick time, players, chunks, entities, plugin time.
- A plugin profiler: time, calls, memory and traps for each plugin, on demand.
- Backups of worlds, with the entities, components and plugin data saved in them, at one tick boundary, of the plugin database, and of the cluster service storage, on a schedule, with restore.
- Crash reports with version, config without secrets, plugin list and the last ticks' replay when recording is on.
- Functions from a world's data pack folder. `function` is built. What else is read from data packs is not part of this milestone ([ADR-0708](../adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)). Scheduling functions, reloading packs and running command blocks are left to [plugins](../design/core.md#the-line) ([#2067](https://github.com/orewyn/orewyn/issues/2067)). What the SDK lacks to run command blocks is an issue ([#1363](https://github.com/orewyn/orewyn/issues/1363)).
- The Query protocol, off by default ([ADR-0254](../adr/ADR-0254-the-query-listener.md)), and the resource pack config keys of vanilla that are still missing.

Out of scope:

- A web panel.

## Design and rules

- RCON and metrics bind to localhost by default, and RCON needs a password; failed tries are limited.
- A backup never stops the tick for longer than the snapshot; measure it.
- Reports and logs never hold secrets or player IP addresses unless the admin asks.

## Shared and reused code

Reuse:

- The command tree, completion and permissions of the chat and commands milestone: the console and RCON are two more senders, not two more parsers.
- `orewyn/src/metrics.rs` and `KernelStats`: `--metrics-out` and the endpoint read one metrics source ([ADR-0055](../adr/ADR-0055-metrics-feature-and-counting-allocator.md)); `orewyn-bench` keeps working.
- The replay recorder of `orewyn-kernel` for the last ticks in a crash report ([ADR-0053](../adr/ADR-0053-the-replay-file-format.md)); trap counts of the kernel for the profiler.
- `WorldStorage` providers, copy-on-write chunks (the temporary worlds milestone) for the snapshot, and the save at one tick boundary.

Build for later:

- One redaction module for config, logs and reports; the security review milestone tests it with a planted secret.
- Backups that copy the files of a world whatever their format, so the world formats milestones get them for free ([ADR-0452](../adr/ADR-0452-backups-copy-the-world-folders.md)). The API freeze milestone uses restore in the update procedure.
- The metrics names as a documented list in `docs/reference/`, generated, because the API freeze milestone freezes them.

## Testing

Integration tests assert what a client observes.

- Each tool through its real interface. A restored backup gives the saved blocks. A forced panic writes a report.

## Benchmarks

- Backup pause against world size; profiler overhead when off (near zero) and on.

## Docs and decisions

- An operations guide, `docs/design/operations.md`, `docs/reference/`.
- Skills: `orewyn-testing` (the profiler).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] All six tools work and are documented.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. Console and RCON. 2. Metrics. 3. Profiler. 4. Backups. 5. Crash reports.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
