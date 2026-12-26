# Milestone: passive mobs

This is the prompt for the passive mobs milestone. It follows the roadmap entry "Passive overworld mobs, one plugin each". Bees and butterflies are the gentle life of a garden.

Status: planned on 2026-12-21, partly built on 2026-12-24. Built: the [entity coverage table](../../crates/orewyn/coverage/storage/entity-types.txt) and its [test](../../crates/orewyn/tests/it/storage/anvil_entity_coverage.rs), which fails on a type with no row or two and compares the table with the registry of the extracted vanilla data ([ADR 0221](../adr/0221-entity-and-poi-files-and-the-coverage-table.md)). Also built: the module `mobs` with the first shared behaviours, so that armadillos, cows, goats, mooshrooms, pigs and sheep walk about, look around, follow their food, breed and grow up, and can be led on leads and tied to fences ([AI design](../design/ai.md#vanilla-mobs)). Rabbits do so too, hop, and run from players. New animals get the variants and colours of vanilla, and herds have babies among them ([looks of new mobs](../design/ai.md#looks-of-new-mobs)). Cod, salmon, tropical fish and pufferfish swim, keep away from players, flop and suffocate on land and can be hunted; schools and puffing are not built. Squids and glow squids swim in pulses, squirt ink, flee when hit and suffocate on land. Armadillos also roll up when scared and shed scutes ([ADR i1267](../adr/i1267-the-shell-of-an-armadillo.md)). Wolves are tamed with bones, sit on command and follow their owner. The swing of a player, arrows, tridents, thrown things and explosions hurt and kill those five and rabbits, which panic and drop their loot and experience; fire, water, blocks and falls hurt them too. A wolf that a player hurts gets angry with the wolves near it and bites ([ADR i1250](../adr/i1250-the-kernel-keeps-a-mob-s-anger.md)). Players place, row and break boats and chest boats ([riding and boats](../design/riding.md)). The breeding of wolves, their fighting for their owner and the ram and long jump of goats are not built. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the passive mobs milestone of orewyn, on top of the mob AI milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: every passive and neutral overworld creature behaves as in vanilla, each as its own plugin that an admin can turn off.

Project context:

- The mob AI milestone gives pathfinding, AI and spawning. The plugin IDs are `vanilla:mobs/<name>`.

## Can start

- After the mob AI milestone. After step 2, each mob can be its own thread.
- Bees (hives) and cats (village beds) need the point of interest index: step 1 of [villagers and raids](villagers-and-raids.md), which can start early.

## Scope

In scope:

- Built: the committed coverage table, which gives every entity type in the registry exactly one milestone, also those that are not mobs (items, projectiles, minecarts, lightning).
- The passive and neutral overworld types of that table: farm animals, pets and mounts, water creatures, ambient creatures, golems.
- The module `mobs` of the vanilla module, and in it the module `behaviour` with the shared behaviours: breeding, growth, taming, following, panic, leashing, anger ([ADR 0670](../adr/0670-the-vanilla-mobs-are-a-native-module.md)). Leashing includes the knot on a fence, which is never saved ([ADR i0625](../adr/i0625-leash-knots-come-with-leashing.md)).
- Riding and boats: the passenger controls, with movement validation.
- Interactions: shearing, milking, saddling, feeding.

Out of scope:

- Hostile mobs, Nether mobs, End mobs, villagers and traders (each has its own milestone). An allay that hears note blocks (vibrations come with hostile mobs, note blocks with pistons and minecarts). Mob loot tables beyond a fixed drop list (loot and stations): mark the list `ponytail:`.

## Design and rules

- The mobs are native code, not WebAssembly, and each keeps its own ID and toggle ([ADR 0670](../adr/0670-the-vanilla-mobs-are-a-native-module.md)). They reach the world and the engine through a trait, never the kernel.
- The default config runs `vanilla:mobs` in every world, as a foundation, not in the default world only ([ADR 0036](../adr/0036-default-world-selection-for-extensions.md)). The Nether mobs and End mobs milestones need this.
- Each mob reads and writes vanilla NBT.
- Behaviour is checked against the vanilla classes of the current version, not against memory or wikis.

## Shared and reused code

Reuse:

- The mob engine, mob test harness and benchmark of the mob AI milestone; living entities, projectiles and the drop table of the combat milestone; the entity NBT codec of the entities milestone. No mob brings its own version of any of them.
- The entity coverage table and its test. A type that the game adds gets its row there.
- The movement validation of the movement milestone for riding.

Build for later milestones:

- The behaviour library, on top of the engine: one module for each behaviour (breeding, growth, taming, following, panic, leashing, anger), used by the milestones from hostile mobs to villagers and raids.
- One small module for each mob. A variant or a close relative is data, not a copy; code that two mobs share moves to the library.
- The entity coverage table, extended by the milestones from hostile mobs to villagers and raids, by pistons and minecarts, and by the audit of the weather and sleep milestone.
- Riding and passenger controls as one module: the strider (Nether mobs) and minecarts (pistons and minecarts).
- A block pattern matcher for built mobs (golems here, the Wither in the Nether mobs milestone).

## Testing

Integration tests assert what a client observes.

- For each mob: it spawns where it should, does its own thing (a test for each), takes damage and drops items.
- Breed two cows; tame a wolf; ride a horse and a boat.
- Turning one mob off stops its spawns and keeps saved ones unchanged.

## Benchmarks

- `mob-herd` with a vanilla mix. Curves linear.

## Docs and decisions

- `docs/design/ai.md`, the coverage table, `docs/guides/plugins.md` (turn mobs off).
- Skills: `orewyn-mob` with the shared behaviours.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Every type given to this milestone has a plugin and a behaviour test.
- [ ] The default config loads them all.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR (the coverage table is built). 2. Shared behaviours with cow as the model. 3. The rest, in groups. 4. Riding and boats.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
