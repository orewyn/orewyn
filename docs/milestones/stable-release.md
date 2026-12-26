# Milestone: stable release

This is the prompt for the stable release milestone. It follows the roadmap entry "Latest Java version only. WIT contracts frozen. Stressor curves published. Parity tiers published". An orchard is what a garden becomes when it is meant to last for years.

Status: planned on 2026-12-21. Not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the stable release milestone of orewyn, on top of the Linear milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: orewyn has its stable release, and the author's survival server runs on it.

Project context:

- The success metrics are in [parity](../design/parity.md). Contracts froze in the API freeze milestone.
- A new Java version can appear at any point; the stable release supports the latest only.

## Can start

- After the Linear milestone and every earlier milestone. The Java SDK milestone counts as done with a failed readiness report.

## Scope

In scope:

- Move to the latest Java version: schema, data, generation, world upgrade fixers, behaviour suites. Contracts stay frozen: a change they need is a new minor version.
- Publish the stressor curves and the parity tier of each first-party plugin.
- Run the success metrics and record each.
- Tag, build and publish the release.

Out of scope:

- Everything after the stable release: Bedrock, other Java versions, sharding, the plugin converter, repository and signing ([overview](../design/overview.md)).

## Design and rules

- No feature work. Only fixes, each with a regression test.
- A new Java version during the milestone repeats the metrics that it can affect.

## Shared and reused code

Reuse, and build nothing new:

- Every recorder and check from earlier milestones for the version update: `cargo xtask extract-data`, `capture`, `reference-chunks`, `codegen`, `reference-upgrades` (world upgrades), `behaviour-record` (redstone test suite), `movement-record` (movement), and the coverage tables of passive mobs and weather and sleep, which name each new block, entity and item.
- `cargo xtask bench` and the Paper comparison of the performance pass, the cluster failure tests of failover, the fuzz command of the security review, the release candidate package test and `cargo xtask release` of the API freeze, the storage conformance suite on all four formats.

Leave for after the stable release:

- The version update as a written procedure with one command for each step, because each new Java version repeats it. A step that needs work by hand is recorded with its reason.

## Testing

Integration tests assert what a client observes.

- Every suite: parity, behaviour, compatibility, storage conformance, cluster failure.

## Benchmarks

- The full suite on one machine that the report describes, because baselines belong to a machine ([ADR-0050](../adr/ADR-0050-baselines-on-the-machine.md)). Paper runs on the same one.

## Docs and decisions

- `CHANGELOG.md`, `docs/design/parity.md`, `docs/design/performance.md`, a guide for the version update.
- Skills: reviewed against the released version.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] 100 % of Tier 1 behaviour tests pass and 100 % of sampled chunks match.
- [ ] The automated test suites pass on the release build, and no Tier 1 issue is open. There is no timed soak run ([ADR-0604](../adr/ADR-0604-no-soak-run-for-the-stable-release.md)).
- [ ] 20 TPS at peak with a 99th percentile under 50 ms, less CPU and memory than Paper.
- [ ] A hot reload on the author's server misses no tick. The first-plugin time of the API freeze milestone (under one hour) still holds. Outside contributors and plugins are counted, with no target.
- [ ] Plugins built with the first release candidate load.
- [ ] Curves and tiers are published.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. Version update. 2. Publish numbers. 3. The test run on the release build. 4. Release.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The roadmap has no milestone for following new Java versions, yet they will appear during the work. The owner decided on 2026-12-21 not to add an update task for each release yet. Until then, this milestone does the move to the latest version.
