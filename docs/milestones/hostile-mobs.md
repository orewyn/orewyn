# Milestone: hostile mobs

This is the prompt for the hostile mobs milestone. It follows the roadmap entry "Hostile overworld mobs". Slugs come out after dark to eat what they can.

Status: planned on 2026-12-21. In part: monster spawners work ([ADR-0505](../adr/ADR-0505-spawners-count-down-in-the-live-state.md)). Built so far: zombies ([#1284](https://github.com/orewyn/orewyn/issues/1284)); creepers ([#1288](https://github.com/orewyn/orewyn/issues/1288)); slimes and magma cubes ([#1289](https://github.com/orewyn/orewyn/issues/1289)); potions and tipped arrows give mobs their effects ([ADR-0503](../adr/ADR-0503-mobs-share-the-effects-of-players.md), [issue 1272](https://github.com/orewyn/orewyn/issues/1272)), and mobs wear, hold, drop, save and pick up gear ([#1273](https://github.com/orewyn/orewyn/issues/1273)). Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the hostile mobs milestone of orewyn, on top of the passive mobs milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: nights and caves are as dangerous as in vanilla.

Project context:

- The coverage table of the passive mobs milestone lists the types.

## Can start

- After step 2 of the passive mobs milestone. It can run beside the passive mobs and Nether mobs milestones. Structure mobs need the structures milestone.
- Nights need the running day cycle of the chat and commands milestone. Tests can set the time with the `time` command.

## Scope

In scope:

- The hostile overworld types of the coverage table, with their equipment, variants and conversions (such as drowning; curing comes with villagers and raids).
- Endermen in every dimension.
- Monster spawners and trial spawners with vaults.
- Structure mobs: guardians, pillagers and other illagers, the warden with sculk sensors and shriekers.
- Difficulty and local difficulty effects. Sunlight burning.

Out of scope:

- Raids and patrol captains' effects (villagers and raids). Weather and lightning changes to mobs (weather and sleep): add the hook here. Phantoms are built here, but the rest timer that spawns them comes with weather and sleep. The redstone output of sculk sensors (the redstone milestones). Vault and trial spawner loot beyond a fixed list (loot and stations): mark the list `ponytail:`.

## Design and rules

- Vibrations are a host service, because more than the warden uses them.
- Drops use the fixed list of the combat milestone until the loot and stations milestone.

## Shared and reused code

Reuse:

- The mob engine and mob test harness of the mob AI milestone, and the behaviour library of the passive mobs milestone. Each mob here is one small module; zombie, skeleton, spider and illager families share one base module each.
- The projectile engine, explosion service and drop table of the combat milestone; the spawn rules of the mob AI milestone for spawners.
- The entity coverage table of the passive mobs milestone.

Build for later milestones:

- Family base modules: zombies and skeletons for Nether mobs (zombified piglins, wither skeletons), zombies for villagers and raids (curing), illagers for villagers and raids (raids).
- Conversion of one mob to another as one behaviour: drowning here, zombification with Nether mobs, curing with villagers and raids, lightning with weather and sleep.
- The vibration service: sculk sensors and the warden here, the allay, and redstone (the redstone milestones).

## Testing

Integration tests assert what a client observes.

- For each mob: it spawns under its rules, attacks with vanilla damage, and dies with its drops.
- A spawner spawns up to its limit. A skeleton burns when the time becomes day. The warden follows a noise.

## Benchmarks

- `night`: a vanilla hostile mix with 1 to 100 players. Curves linear.

## Docs and decisions

- The coverage table, `docs/design/ai.md`.
- Skills: none new; update `orewyn-mob` for vibrations.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Every type given to this milestone has a plugin and a behaviour test.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR for vibrations. 2. Melee mobs. 3. Ranged and special mobs. 4. Spawners. 5. Warden.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
