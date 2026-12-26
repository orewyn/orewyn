# Milestone: redstone

This is the prompt for the redstone milestone. It follows the roadmap entry "Redstone in parity mode: vanilla update order, one region". A drip line sends water along a pipe in a set order.

Status: planned on 2026-12-21. In progress (dust, torches, repeaters, comparators, inputs and receivers work on the server since 2026-12-24, and a loaded circuit stays in one region). Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

Built as of 2026-12-23:

- The redstone engine, `orewyn::vanilla::redstone` ([redstone](../design/redstone.md) lists what is verified and what is not).
- `vanilla:redstone` in a running world: dust, torches, repeaters, comparators, levers, buttons, pressure plates, tripwires, targets and receivers ([ADR i0234](../adr/i0234-redstone-runs-inside-the-kernel-writer.md), [ADR i0235](../adr/i0235-the-kernel-notes-which-entities-touch-a-block.md)). Arrows hold wooden buttons down and hit targets ([ADR i0599](../adr/i0599-arrows-reach-blocks-through-the-flight-and-the-touch-list.md)). Powered TNT is primed and explodes ([ADR i0202](../adr/i0202-explosions.md)). Not yet, because what they need is not built: sculk sensor output (vibrations).
- One region: the sections of a loaded circuit near a player are active ([ADR i0236](../adr/i0236-circuit-sections-are-active.md)).
- The circuit harness and its recorder ([ADR 0176](../adr/0176-circuit-cases-are-data-and-vanilla-records-them.md)): cases in `crates/orewyn/tests/vanilla/redstone/cases`, run against the engine on every tick by `tests/redstone/circuits.rs`, recorded by `cargo xtask behaviour-record`. It runs the engine on an in-memory host and on the kernel's block writer, not on `orewyn-sdk-test`.

---

You are a senior Rust engineer. You build the redstone milestone of orewyn, on top of the villagers and raids milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: redstone circuits behave as in vanilla, including update order, tick timing and quirks such as quasi-connectivity.

Project context:

- The breaking and placing milestone built neighbour updates and the block behaviour contract (shared, routed by block); the fluids and portals milestone built scheduled ticks in vanilla order.
- Parity redstone is Tier 1 ([parity](../design/parity.md)).

## Can start

- After the inventories milestone (container signals) and the fluids and portals milestone. It does not need the mobs of the entities and mobs milestones, so it can run beside them; pressure plates and tripwires need the entities milestone, targets need the projectiles of the combat milestone, and sculk sensor output needs the hostile mobs milestone.

## Scope

In scope:

- `vanilla:redstone`: dust, torches, repeaters, comparators, levers, buttons, pressure plates, tripwire, lamps, targets, doors, trapdoors, gates and TNT as receivers, container signals, the redstone output of sculk sensors.
- The behaviour test harness: a committed test builds a circuit, gives inputs and checks the outputs on each tick.
- `cargo xtask behaviour-record`, in its first form: run a harness case in the vanilla server and record the state on each tick, so the expected values here come from vanilla. The redstone test suite milestone extends it.
- One region: a circuit's sections belong to one region while it is loaded.

Out of scope:

- Pistons, observers, hoppers, droppers, dispensers, rails, minecarts (pistons and minecarts). Daylight detectors, lightning rods, lecterns and jukeboxes (weather and sleep, with the time, weather, books and records that drive them). The performance mode (fast redstone).

## Design and rules

- Copy the current vanilla update code, including its order and the neighbour update limit. Read the classes of this version first; the redstone engine has changed between versions, and any experimental variant stays off.
- Order is never taken from a hash map. A replay gives the same circuit state.
- `vanilla:redstone` provides `orewyn:block-behaviour/api` for its blocks, so its kind is foundation and it can be native. [Plugins](../design/plugins.md) lists it as an extension example: correct that table in the same commit as the ADR.
- Regions merge in the prepare phase, before the tick runs ([scopes](../design/plugins.md#parallelism)). A circuit near a border joins its regions there, never in the middle of an update chain.

## Shared and reused code

Reuses:

- `orewyn-sdk-test` (`Scenario`, `ObservationLog`, `at_every_declared_scope`) for the tests of the plugin. Its step lasts three ticks, so add observation on each tick there. The circuit cases keep their own runner.
- `orewyn::schematic` to describe circuits, and the block batches of the breaking and placing milestone to place them.
- The vanilla server runner in `crates/orewyn/src/bin/xtask/reference/server.rs`, the only one: the behaviour recorder and `cargo xtask capture` use it.
- The neighbour updates of the breaking and placing milestone and the scheduled ticks of the fluids and portals milestone, with no redstone queue of its own.
- `orewyn-bench` for `redstone`, and `cargo xtask replay` for the determinism check.

Builds for later:

- Harness and case format, independent of the engine under test: pistons and minecarts adds cases, the redstone test suite adds the catalogue, fast redstone runs all of them on the second engine, and the performance pass runs them after each optimisation.
- The behaviour recorder: the redstone test suite milestone, and any later milestone that needs vanilla's state on each tick.
- Signal strength and power queries as one public module: pistons and minecarts and fast redstone.

One recorder, `crates/orewyn/java/BehaviourOracle.java`, records the circuit cases and the block cases of [breaking and placing](breaking-and-placing.md). Their formats differ: a circuit case states what to watch on each tick, a block case records each changed block after each step.

## Testing

Integration tests assert what a client observes.

- A table of circuits (clock, latch, comparator subtraction, quasi-connectivity, zero tick cases) with the expected state on each tick.
- A circuit across a section border behaves the same as inside one.
- A region-scope run gives the same results.

## Benchmarks

- `redstone`: clocks and long lines, 100 to 100,000 active components. Linear.

## Docs and decisions

- A new `docs/design/redstone.md`, `docs/design/plugins.md` (the kind of `vanilla:redstone`), `docs/design/parity.md` (the suite), `docs/glossary.md` (quasi-connectivity).
- Skills: `orewyn-testing` covers circuit tests.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Every listed component matches vanilla on the table.
- [ ] The suite runs in the commit checks.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: the plugin kind and the region rule (both written, 0177 and 0178). 2. Harness and recorder (built). 3. Dust and torches. 4. Repeaters and comparators. 5. Inputs and receivers.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
