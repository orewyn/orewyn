# Milestone: performance pass

This is the prompt for the performance pass milestone. It follows the roadmap entry "Performance pass: stressor curves for the integrated foundations and the example clusters". A soil survey measures the whole field before the next planting.

Status: planned on 2026-12-21. Not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the performance pass milestone of orewyn, on top of the weather and sleep milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: orewyn's cost is known for a full survival instance and a full minigame instance, every curve is as flat as it can be, and it uses less CPU and memory than Paper.

Project context:

- The benchmark tool and gate exist since the benchmark tool milestone. The overworld milestone measured `vanilla:overworld` at about 30 times vanilla's fill time for each chunk ([performance](../design/performance.md)); check what is left of that gap.
- Success metrics: [parity](../design/parity.md).

## Can start

- After the weather and sleep milestone. The Paper comparison needs a Paper release for the Java version that orewyn supports; if there is none, report it. Do not wait for this milestone to fix a gap that blocks use.

## Scope

In scope:

- Integrated scenarios with all first-party foundations: a survival example and a minigame example, with realistic behaviours.
- A comparison with Paper on the same hardware and world, scripted.
- Profile, then fix the largest costs: each fix with its before and after number.
- Memory per loaded chunk, per player, per entity, against the estimates.

Out of scope:

- New features. Multiple instances (proxy and clusters milestones).

## Design and rules

- Measure first. No change without a profile that points at it.
- A change that breaks parity is not allowed; it becomes a Tier 2 option or is dropped.
- The Paper comparison is run by hand and never joins the gate: the gate covers orewyn only ([benchmark tool](benchmark-tool.md)).
- The swarm is valid up to 512 players on 4 cores ([performance](../design/performance.md)). A larger peak needs a second load machine; report the limit, not an invalid run.
- Paper is downloaded from its own site and never committed.

## Shared and reused code

Reuses:

- `orewyn-bench`: scenarios, behaviours, curve fitting, baselines and reports. No second load tool, for Paper either.
- The child process sampler in `crates/orewyn/src/tools/bench/runner/process.rs`, extended to start a jar, so both sides are measured in one way; the vanilla server runner that the redstone milestone extracted in `xtask`.
- The scenarios of the milestones from blocks and players to weather and sleep as parts of the integrated ones, and the lobby and match example of chat and commands as the minigame.
- The behaviour catalogue of the redstone test suite and the parity checks of the worlds milestones after each optimisation; the difference list of fast redstone for a new Tier 2 option.

Builds for later:

- `cargo xtask bench-compare`, one command that runs a scenario on orewyn and on an external jar and writes one table: the external instances milestone starts its instances with the same code, the stable release repeats the comparison.
- The two integrated scenarios: the proxy milestone runs them through a proxy, operations measures its profiler on them, the stable release publishes them.
- Memory for each chunk, player and entity as `orewyn-bench` metrics: the metrics endpoint of the operations milestone reports the same names.

## Testing

Integration tests assert what a client observes.

- The whole parity and behaviour suites pass after each optimisation.

## Benchmarks

- The two integrated scenarios join the bench gate, sized to stay fast; the gate and the full sizes run by hand ([ADR-0208](../adr/ADR-0208-performance-does-not-block-merges.md)).

## Docs and decisions

- `docs/design/performance.md` with all curves and the Paper comparison.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] The author's server peak runs at 20 TPS with a 99th percentile under 50 ms.
- [ ] CPU and memory are lower than Paper on both examples.
- [ ] No unexplained quadratic curve is left.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. Scenarios. 2. Paper comparison. 3. Profiles and fixes, largest first. 4. Publish.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The owner gives the peak player count and world of their server, which sets the survival scenario.
