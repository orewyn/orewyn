# Milestone: mob AI

This is the prompt for the mob AI milestone. It follows the roadmap entry "AI foundation: native pathfinding, goals and brains, spawning, mob caps". A worm's trail shows how it found its way through the soil.

Status: planned on 2026-12-21. Pathfinding and its host service, the movement of mobs that walk ([ADR i0206](../adr/i0206-living-entities-on-physics.md), [issue 206](https://github.com/orewyn/orewyn/issues/206)), the measurement, goals and brains, the sensor service ([ADR i0637](../adr/i0637-sensors-answer-many-mobs-in-one-call.md)) the spawn cycle ([ADR i0207](../adr/i0207-the-spawn-cycle.md)), the SDK module with its example mob ([ADR i0208](../adr/i0208-plugin-mobs-steer-through-one-batched-call.md)) spawn rules for plugin mobs ([ADR i0728](../adr/i0728-plugin-mobs-join-the-spawn-cycle.md)), the mobs that structure templates hold ([ADR i0209](../adr/i0209-plugin-mobs-of-structure-templates.md)), the animals of generation ([ADR i0682](../adr/i0682-animals-of-new-chunks.md)) and the mobs of structures ([ADR i0683](../adr/i0683-the-spawn-cycle-reads-structures-from-chunk-data.md)) are built, and so is the mob test harness, as the harness's arena ([ADR i0727](../adr/i0727-the-arena-is-a-superflat-world.md)). Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the mob AI milestone of orewyn, on top of the combat milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: a mob plugin can make a creature that finds paths, chooses what to do, spawns and despawns like vanilla, at a cost for each mob that stays flat.

Project context:

- Pathfinding is a native host service that works on batches ([data model](../design/data-model.md)). A mob tick is budgeted at about 5 µs ([performance](../design/performance.md)).

## Can start

- After the combat milestone. Pathfinding can start after the movement milestone, and the measurement (step 1) after the entities milestone. Spawning in structures needs the structures milestone.
- Spawning reads the time of the world. The running day cycle comes with the chat and commands milestone.

## Scope

In scope:

- A pathfinding host service: walk, swim, fly and climb, with vanilla's node costs, batched, as pool jobs with a path cache and a limit for each tick.
- Goals (priority selector) and brains (memories, sensors, activities, schedules), as vanilla splits them: the engine is `orewyn_shared::ai`, and a schedule is timeline data in 26.4.1 ([AI design](../design/ai.md#goals-and-brains)).
- Living entity movement on `vanilla:physics`. Built for the mobs that walk: goals and paths steer them with a `Drive` and a yaw. Those with their own movement come with their mobs.
- The spawn cycle: categories, caps, spawn rules by biome, light and block, structure spawns, despawning. The animals that vanilla places while it generates a chunk, which the overworld milestone left out.
- An `orewyn::mobs` SDK module and one example mob.
- Mobs through the structure entity hook of the entities milestone.

Out of scope:

- The vanilla mobs (the milestones from passive mobs to villagers and raids).

## Design and rules

- The vanilla mobs are native ([ADR 0670](../adr/0670-the-vanilla-mobs-are-a-native-module.md)), so this measurement is for third-party mobs. Decide where their AI code runs before you write it: measure a goal selector in WebAssembly against a native service with WebAssembly decisions, for 10,000 mobs. Measure memory too: each plugin ID has its own copy in each region ([ADR 0074](../adr/0074-no-copy-sharing-and-no-job-api.md)), at about 0.3 to 0.4 MiB today, and there will be about 80 mob IDs. Report the numbers and record the choice in an ADR. Every mob milestone depends on it. Done: [ADR i0205](../adr/i0205-goals-and-brains-run-in-the-mob-s-own-code.md).
- A plugin gets one batched call for all its mobs in a tick. Sensors are host services, not per-mob calls.
- By default AI ticks as often as in vanilla, which has no lower rate for distant mobs. The lower rate far from players of [performance](../design/performance.md) is Tier 2: a setting, off by default.
- The path limit counts work, not time, and results apply in entity-ID order, so a replay matches on any worker count.
- Mob caps are for a world, but regions tick in parallel. An ADR says how regions share the count with the same result on any worker count.
- Randomness comes from a seeded generator for each entity.

## Shared and reused code

Reuse:

- `vanilla:physics` and the collision shapes of the movement milestone; the spatial grid of the entities milestone for sensors; living entities of the combat milestone.
- `orewyn-kernel` `tick/pool.rs` for path jobs, and the query columns and command buffer for the batched mob call.
- `orewyn-vanilla-gen` `random` (`WorldgenRandom`) for mobs placed during generation, and its `biome` and `features` data readers for spawn rules.
- `orewyn-bench` scenarios and `orewyn-kernel` `replay` for the position check.

Build for later milestones:

- One mob engine, used by the milestones from passive mobs to villagers and raids, and by third parties through `orewyn::mobs`: movement, goals, brains, sensors, paths, spawning. A mob is one small module that declares attributes, goals or a brain, spawn rules and its own few actions. The engine names no mob.
- A mob test harness in `orewyn-sdk-test`: an arena, a mob, a time limit and an expected observation, used by each mob's behaviour test.
- A parametrised mob benchmark (mix, count, spread) in `bench/`: `mob-herd`, `night`, `nether` and `village` are data files on it.

## Testing

Integration tests assert what a client observes.

- The example mob walks around a wall to reach a player, avoids lava, and despawns far from players.
- Spawning fills the cap and no more, in the right biomes and light.
- A replay gives the same mob positions.

## Benchmarks

- `mob-idle`, `mob-chase` and `pathfinding`, 100 to 20,000. Curves linear. Target 10,000 idle mobs within one tick on 4 cores, spread over at least 4 regions, because one region ticks on one core. Report the single-region number too.

## Docs and decisions

- A new `docs/design/ai.md`, `docs/design/performance.md`, `docs/glossary.md` (goal, brain, mob cap).
- Skills: a new skill `orewyn-mob`.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] The example mob behaves as described and is under 200 lines.
- [ ] The 10,000 mob target is met, or the gap is reported with options.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. The measurement and ADR. 2. Pathfinding. 3. Goals and brains. 4. Spawning and caps. 5. SDK, example, skill.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The measurement comes first because a wrong choice here is paid for in every mob plugin.
