# Milestone: Nether mobs

This is the prompt for the Nether mobs milestone. It follows the roadmap entry "Nether mobs". Embers glow under the ash.

Status: planned on 2026-12-21. Not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the Nether mobs milestone of orewyn, on top of the hostile mobs milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: the Nether has its creatures, bartering and the Wither.

Project context:

- The Nether generates since the Nether and structures milestones; portals work since the fluids and portals milestone.

## Can start

- After step 2 of the passive mobs milestone and after the fluids and portals milestone. It can run beside the hostile mobs milestone, except zombified piglins and wither skeletons, which need the zombie and skeleton families of that milestone (steps 2 and 3). The strider needs riding (step 4 of passive mobs). Fortress and bastion spawns need the structures milestone.

## Scope

In scope:

- The Nether types of the coverage table, including piglin brains and bartering, the strider as a mount, and fortress spawns.
- The Wither: the summon pattern, the fight, the boss bar and the skulls.

Out of scope:

- Barter loot beyond the vanilla barter table (this milestone reads that one table; the general loot engine of the loot and stations milestone replaces the reader: mark it `ponytail:`).

## Design and rules

- Zombification and the other dimension rules follow the world's dimension type.
- The Wither's block breaking goes through the block pipeline.
- Piglins use the brains of the mob AI milestone. If a brain feature is missing, extend the engine, not the piglin.

## Shared and reused code

Reuse:

- The mob engine and mob test harness of the mob AI milestone, and the behaviour library of the passive mobs milestone (anger, riding for the strider, the block pattern matcher for the Wither). Each mob here is one small module.
- The zombie and skeleton base modules and the conversion behaviour of the hostile mobs milestone, for zombified piglins, wither skeletons and zombification.
- The projectile engine and explosion service of the combat milestone, and boss bars from `host:display/write` (the plugin display milestone).

Build for later milestones:

- A boss module (health bar for the players near it, phases, a saved state): the dragon in the End mobs milestone; its bar also serves raids in villagers and raids.
- The barter table reader behind one function, so the loot and stations milestone swaps in the loot engine without a change to piglins.

## Testing

Integration tests assert what a client observes.

- A test for each mob. A piglin barters for gold. A player builds and kills the Wither.

## Benchmarks

- `nether`: a vanilla mix. Curves linear.

## Docs and decisions

- The coverage table.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Every type given to this milestone has a plugin and a behaviour test.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. Simple mobs. 2. Piglins and hoglins. 3. The Wither.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
