# Milestone: pistons and minecarts

This is the prompt for the pistons and minecarts milestone. It follows the roadmap entry "Pistons, observers, hoppers, droppers, rails, minecarts". A water wheel turns moving water into moving parts.

Status: planned on 2026-12-21. Pistons, observers, hoppers, droppers, dispensers, the crafter, rails, the plain, chest, hopper, furnace and TNT minecarts, note blocks, bells, copper bulbs and the signal of trapped chests are built, and every dispense behaviour of the vanilla data. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the pistons and minecarts milestone of orewyn, on top of the redstone milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: the moving and item-handling parts of redstone work as in vanilla, so farms and transport run.

Project context:

- The redstone milestone built signals, the harness and the behaviour recorder. The passive mobs milestone built riding and boats.

## Can start

- After the redstone and entities milestones. Riding minecarts needs passive mobs. Dispense behaviours need what they dispense: projectiles and TNT from the combat milestone, boats and shearing from passive mobs. The spawner minecart needs hostile mobs.

## Scope

In scope:

- Pistons and sticky pistons with block moving, slime and honey sticking, moving entities.
- Observers, hoppers with vanilla transfer order and cooldowns, droppers, dispensers with each dispense behaviour, the crafter.
- Rails of each kind, minecarts of each kind with their physics, riding them.
- Note blocks, bells, copper bulbs and every other block that reads or gives a signal, listed in the coverage table of the breaking and placing milestone.

Out of scope:

- The experimental minecart physics. Command blocks and their minecart: list them for the operations milestone.
- Daylight detectors, lightning rods, lecterns and jukeboxes (weather and sleep).

## Design and rules

- A moving block is a block entity during the push, saved as vanilla saves it.
- Hoppers sleep when nothing near them changed, without changing observable timing.

## Shared and reused code

Reuses:

- The harness, the behaviour recorder and the signal module of the redstone milestone. Each contraption is a case, not a test with its own setup.
- The containers and item stacks of the inventories milestone, the entity framework and spatial grid of the entities milestone, the riding code of passive mobs, and `vanilla:physics` for carts and pushed entities.
- The coverage table test of the breaking and placing milestone; `orewyn-anvil` and `cargo xtask reference-chunks --verify` for the save in the middle of a push.

Builds for later:

- One item transfer module for hoppers, droppers, the crafter and hopper minecarts, over any container: loot and stations (brewing stands) and weather and sleep (jukeboxes) plug in.
- A dispense behaviour table, one small entry for each item, with a coverage test: the loot and stations and weather and sleep milestones add entries.

## Testing

Integration tests assert what a client observes.

- Flying machine, item sorter, hopper clock, piston door and a minecart line in the harness.
- A save in the middle of a push loads in vanilla.

## Benchmarks

- `hoppers` (100 to 100,000) and `minecarts`. Linear; idle hoppers near zero.

## Docs and decisions

- `docs/design/redstone.md`.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] The contraption tests pass with vanilla timing.
- [ ] The block coverage table has no redstone block left, apart from those listed for the weather and sleep and operations milestones.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. Pistons. 2. Observers and note blocks. 3. Hoppers, droppers, dispensers. 4. Rails and minecarts.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
