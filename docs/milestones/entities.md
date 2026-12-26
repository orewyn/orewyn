# Milestone: entities

This is the prompt for the entities milestone. It follows the roadmap entry "Entity framework: tracking, spatial grid, item entities, experience. Display entities". The first worm in the soil is the first thing that moves there on its own.

Status: planned on 2026-12-21. Built so far: tracking and the spatial grid ([ADR 0665](../adr/0665-tracking-in-the-tick.md), [issue 187](https://github.com/orewyn/orewyn/issues/187)), Anvil entity files read and written, with entity data from 1.18 on upgraded ([ADR i0191](../adr/i0191-entity-data-is-upgraded-as-it-loads.md), [issue 191](https://github.com/orewyn/orewyn/issues/191)), and item entities and experience orbs, not yet saved ([ADR i0188](../adr/i0188-loose-items-and-orbs.md), [issue 188](https://github.com/orewyn/orewyn/issues/188)), and plugin entities with their spawn and remove events ([ADR i0194](../adr/i0194-plugin-entities.md), [issue 194](https://github.com/orewyn/orewyn/issues/194)), and display and interaction entities for plugins ([ADR i0189](../adr/i0189-display-entity-data.md), [issue 189](https://github.com/orewyn/orewyn/issues/189)), and armour stands, item frames, glow item frames and paintings that players place, shown and saved ([ADR i0190](../adr/i0190-placed-entities-live-in-their-chunk.md), [issue 190](https://github.com/orewyn/orewyn/issues/190)), and those four kept in the copies of Anvil and Slime templates ([issue 192](https://github.com/orewyn/orewyn/issues/192)); entities in schematics ([ADR i0660](../adr/i0660-schematics-hold-entities.md), [issue 660](https://github.com/orewyn/orewyn/issues/660)), and the item frame with the elytra that generation hangs in an end city ship ([ADR i0193](../adr/i0193-one-list-of-structure-entities.md), [issue 193](https://github.com/orewyn/orewyn/issues/193)), and the two armour stands that generation places in a taiga village armoury ([ADR i0882](../adr/i0882-template-armour-stands.md), [issue 882](https://github.com/orewyn/orewyn/issues/882)). The rest is not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the entities milestone of orewyn, on top of the chat and commands milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: the world holds entities that players see move: dropped items, experience orbs, display entities and simple hanging entities, saved as vanilla saves them.

Project context:

- The store is ECS shaped ([data model](../design/data-model.md)). Every entity that a client sees goes through the entity tracker; the fluids and portals milestone added a minimum falling block.
- Anvil entity files are kept unchanged since the overworld milestone.

## Can start

- After the fluids and portals milestone, for the falling block; item entities need the inventories milestone. Tracking and the spatial grid can start after the movement milestone.
- Entity upgrades need the world upgrades milestone, template entities the temporary worlds milestone, structure entities the structures milestone.

## Scope

In scope:

- Entity types from the registry, their metadata, spawn, move, teleport, remove, velocity and passengers.
- A spatial grid for each region, and tracking with vanilla ranges and update rates.
- Item entities: drop, merge, pick up, despawn. Experience orbs and the player experience bar.
- Display entities (block, item, text) and interaction entities. Holograms: `cooper` computes the layout and stays pure, an SDK wrapper spawns it ([cooper design](https://github.com/orewyn/cooper/blob/main/docs/design/cooper.md)).
- Armour stands, item frames, paintings: placed, shown and saved. Clicks and hits on them come with the combat milestone. Leash knots come with leashing in [passive mobs](passive-mobs.md) ([ADR i0625](../adr/i0625-leash-knots-come-with-leashing.md)).
- Anvil entity files read and written; unknown entities are kept unchanged. Entity data from 1.18 on is upgraded, which the world upgrades milestone left to this one.
- Entities in templates and schematics, which the temporary worlds milestone and the SDK kit left to this milestone.
- The hook for structure entities that [structures](structures.md) drops. Types that exist here (item frames) spawn now; a mob type spawns once its plugin exists.
- Plugin entities: spawn, read, move, remove, attach components; spawn and remove events.
- Replace the `ponytail:` shortcuts of the blocks and players milestones: player tracking, item drops and the flight of the falling block.

Out of scope:

- Health, damage and projectiles (combat). AI (mob AI). Mobs (passive mobs onwards). Vehicles (passive mobs, pistons and minecarts).

## Design and rules

- Entity IDs are stable; the edge maps them to client IDs.
- An entity belongs to the region of its section and moves with it. A handle outside the region returns `outside-region`.
- Systems run in entity-ID order. Physics for items copies vanilla.
- Each update is encoded once and sent to all watchers.
- Plugin-spawned entities that must not persist say so; they go when the plugin is turned off or removed. A hot reload keeps them.
- The largest reach of one entity in one tick is declared and tested against the region merge buffer ([ADR 0065](../adr/0065-region-merge-split-and-keys.md)).

## Shared and reused code

Reuse:

- The store and region partitions of `orewyn-kernel` (`store`, `partition`, `region`) and its query columns: an entity is a store entity, not a second model.
- The player tracking and falling block of the blocks and players milestones, folded into the new code and then deleted; `vanilla:physics` (the movement milestone) for movement; the item stack codec (the inventories milestone).
- `orewyn-anvil` `region` for the entity files, and `vanilla:upgrade` (the world upgrades milestone) with its one-module-per-step fixers.
- `cooper` for hologram layout, `orewyn-testclient` and `orewyn-sdk-test` for observations, `orewyn-bench` scenarios.

Build for later milestones:

- One tracking module and one spatial grid with a documented query API (box, radius, nearest): used by the combat (hits, explosions), mob AI (sensors) and pistons and minecarts (hoppers, minecarts) milestones.
- An entity NBT codec with one small module for each entity family: the milestones from passive mobs to villagers and raids, and pistons and minecarts, add modules only.
- Entity observations in `orewyn-testclient` and `orewyn-sdk-test` (seen, moved, gone, metadata), used by every later entity test.
- The structure entity hook, used by the milestones from passive mobs to villagers and raids.

## Testing

Integration tests assert what a client observes.

- A broken block drops an item that falls, merges and is picked up.
- A client that walks away stops seeing an entity; coming back sees it at its place.
- Entities survive a restart and open in vanilla.
- A hologram from `cooper` shows its text.
- A region merge and split loses no entity.

## Benchmarks

- `entities`: 100 to 50,000 items, spread and clustered; `tracking`: players times entities. Goal near linear ([performance](../design/performance.md)); record the unit cost of one entity tick.

## Docs and decisions

- `docs/design/data-model.md` (entities, tracking), `docs/design/worlds.md` (entity files), `docs/design/cooper.md` in orewyn/cooper (holograms built), `docs/guides/plugins.md`, `docs/glossary.md` (tracking, display entity).
- Skills: `orewyn-game-logic`, `orewyn-cooper`, `orewyn-scopes`.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Items, orbs and displays behave as vanilla.
- [ ] Tracking is near linear on the spread benchmark.
- [ ] Vanilla entity data round-trips, and 1.18 entity data upgrades.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: the entity model, the grid. 2. Store and tracking. 3. Items and orbs. 4. Displays and hanging entities. 5. Anvil entities and the SDK.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
