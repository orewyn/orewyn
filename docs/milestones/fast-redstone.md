# Milestone: fast redstone

This is the prompt for the fast redstone milestone. It follows the roadmap entry "Performance-mode redstone as an alternative foundation (parity Tier 2, the admin must enable it)". A sprinkler does the job of many watering cans at once.

Status: planned on 2026-12-21. Not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the fast redstone milestone of orewyn, on top of the redstone test suite milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: an admin can turn on a faster redstone engine for a world, knowing that timing or order can differ.

Project context:

- Redstone is behind the block behaviour contract, which is shared and routed by block, so the host does not refuse a second provider by itself. The design names a signal graph ([performance](../design/performance.md)).

## Can start

- After the redstone test suite milestone.

## Scope

In scope:

- `orewyn:redstone-performance`, native: compile circuits to a signal graph, recompile on change, fall back to parity behaviour for parts it cannot compile.
- Config per world. Its manifest declares Tier 2. A startup log line says which worlds use it.
- A list of every known difference from parity.

Out of scope:

- Changing the default. Changes to parity redstone.

## Design and rules

- Two providers that claim the same block in one world stop the start, with a message that names both. If the breaking and placing milestone did not build that check, add it to the host for every shared block provider.
- It is never on by default, and `[plugins] preset = "performance"` does not turn it on: the preset changes scope only ([ADR 0075](../adr/0075-the-performance-preset.md)).
- Switching engines on a saved world keeps the block states valid for both.
- Write the engine from the behaviour, not from another project's code; check licences of anything you read.

## Shared and reused code

Reuses:

- The redstone test suite catalogue and harness with the engine as a parameter, and the same `redstone` scenarios of `orewyn-bench`.
- `vanilla:redstone` as the fallback, called as a library: a part that the graph cannot compile runs the parity code, not a copy of it.
- The signal module of the redstone milestone and the per-world plugin config (`worlds` setting).

Builds for later:

- The difference list as data that the suite reads, so a difference that is not listed fails: the stable release publishes it, and other Tier 2 options (performance pass) use the same form.
- The comparison of two providers on one scenario in `orewyn-bench`: the performance pass.

## Testing

Integration tests assert what a client observes.

- The redstone test suite runs against it: each case passes or is on the difference list.
- A world moves from parity to performance and back with no broken circuit.

## Benchmarks

- The same `redstone` scenarios for both engines. Target at least 5 times less tick time on large circuits; report the real figure.

## Docs and decisions

- `docs/design/redstone.md`, `docs/guides/worlds.md`, `docs/design/parity.md`.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] An admin enables it for one world by config.
- [ ] The speed-up and the differences are published.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR for the graph. 2. Compiler for dust, torches, repeaters, comparators. 3. Fallback. 4. Suite and numbers.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
