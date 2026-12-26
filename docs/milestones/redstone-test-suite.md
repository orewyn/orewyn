# Milestone: redstone test suite

This is the prompt for the redstone test suite milestone. It follows the roadmap entry "The technical behaviour test suite passes". A pest check walks each row and looks under each leaf.

Status: planned on 2026-12-21. Not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the redstone test suite milestone of orewyn, on top of the pistons and minecarts milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: technical players' contraptions work: a published suite of technical behaviours passes in full.

Project context:

- The redstone milestone built the harness and the first `cargo xtask behaviour-record`; it and the pistons and minecarts milestone have tests for the parts. This milestone tests the combinations that players depend on.

## Can start

- After the pistons and minecarts milestone. Mob farm cases need hostile mobs; iron, villager and raid farms need villagers and raids.

## Scope

In scope:

- A catalogue of technical behaviours (farms, sorters, flying machines, tick order tricks, chunk loading and border cases, mob farm spawning), each with a source and a test.
- `cargo xtask behaviour-record` grows to every kind of case in the catalogue: entities, items in containers, chunk loading and spawn counts. Every expected value comes from a recording, not from memory.
- Fix every failure, each with its regression test first ([ADR-0016](../adr/ADR-0016-regression-test-before-fix.md)).

Out of scope:

- New redstone features. Behaviour that depends on vanilla's load order or hash order: list each with the reason.

## Design and rules

- Tests are orewyn's own builds. Do not copy worlds or schematics that others made without a licence that allows it.
- The vanilla server stays optional for running the suite ([parity](../design/parity.md)).

## Shared and reused code

Reuses:

- The harness, case format and recorder of the redstone milestone. A case is data plus its recording; a case that needs new harness code extends the harness for all.
- `at_every_declared_scope` of `orewyn-sdk-test` for the scopes. Workers are set as in `crates/orewyn/tests/common/regions.rs`; move that setting into the harness.
- `cargo xtask replay` to examine a failed case.

Builds for later:

- The catalogue as a list that any engine can run: fast redstone (with its difference list), the performance pass and the stable release.
- A coverage test that fails when a catalogue entry has no case or no recording: the weather and sleep milestone uses the same check for its audit.

## Testing

Integration tests assert what a client observes.

- The suite itself, at instance and region scope, on 1 and 8 workers.

## Benchmarks

- The suite's largest cases join `redstone` in the bench gate, which is run by hand ([ADR-0208](../adr/ADR-0208-performance-does-not-block-merges.md)).

## Docs and decisions

- `docs/design/parity.md` (the catalogue and the known differences), a guide for adding a case.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] 100 % of the catalogue passes, apart from the listed load-order cases that the owner accepted.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR for the catalogue. 2. Recorder extensions. 3. Cases. 4. Fixes.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The suite is orewyn's own catalogue, not one third-party test world, because of licences. Name a world you want to run and it can be added as a local, uncommitted check.
2. Recorded expected states are committed as orewyn's test data. The owner approved this on 2026-12-21 ([ADR-0104](../adr/ADR-0104-recorded-vanilla-results-as-test-data.md)).
