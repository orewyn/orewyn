# Milestone: breaking and placing

This is the prompt for the breaking and placing milestone. It follows the roadmap entry "Block breaking and placing. Block-behaviour contract. Setting blocks in bounded batches". A trowel is the tool that digs a hole and sets a plant in it.

Status: planned on 2026-12-21, partly built on 2026-12-22. Built: the block behaviour contract and `vanilla:blocks` with a coverage table, digging and placing from the creative hotbar, neighbour and shape updates, light updates, bounded plugin writes with block entities, and large builds split by the SDK with the `cooper` shapes, block text and schematics ([ADR-0216](../adr/ADR-0216-large-builds-by-plugins.md)). Light after a change is updated with vanilla's queues ([ADR-0215](../adr/ADR-0215-block-changes-update-light-with-queues.md)); the light oracle makes random changes and the `block-edit` benchmark exists, but neither has run yet. Structure data is placed by plugins: block entities through `host:blocks/write` and vanilla structure files through the SDK ([ADR-0259](../adr/ADR-0259-plugins-place-structure-files.md)). Open: a session with a vanilla client. Written before the milestones under it were built: check it against what they built, and against the [roadmap](../design/roadmap.md), before you start.

---

You are a senior Rust engineer. You build the breaking and placing milestone of orewyn, on top of the movement milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a player breaks and places every vanilla block with vanilla's timing, shape and neighbour rules; light follows the change; plugins can stop, change and react to it.

Project context:

- [client events](client-events.md) raises events for arm swing, dig, use item on a block (place), use item and held slot change. Cancelling them changes no block, because clients cannot change blocks before this milestone.
- The temporary worlds milestone added a small `host:blocks/write` with no updates. The overworld milestone lights chunks once.
- Items and inventories arrive in the inventories milestone, so placing in this milestone uses the creative hotbar.

## Can start

- After the movement milestone, track B of the client events milestone and the block write of the temporary worlds milestone. The light update queue (step 3) needs only track D of the overworld milestone and can start earlier.

## Scope

In scope:

- An engine contract `orewyn:block-behaviour/api` (shared, routed by block), and `vanilla:blocks`, native: placement state (facing, halves, waterlogging), shape updates, neighbour updates in vanilla order, multi-block blocks (doors, beds, tall plants), support rules.
- Digging: start, cancel, finish, the break time check for survival, instant break in creative, the block change acknowledgement sequence.
- The dig and place events of the client events milestone now decide real changes: cancelling one keeps the block in the world and puts it back on the client. The events keep their names and fields.
- `host:blocks/write` grows: bounded batches, a flag for updates or no updates, structure block data with block entities.
- Light updates in `vanilla:lighting`.
- Block changes to clients, batched for each chunk section; block entity updates.
- A minimum item registry and the creative hotbar (`set_creative_mode_slot`), with held item sync.
- The SDK places the shapes, block text, schematics and structure files of `cooper`. cooper itself stays pure ([cooper design](https://github.com/orewyn/cooper/blob/main/docs/design/cooper.md)).

Out of scope:

- Drops as item entities (the entities milestone) and loot tables (the loot and stations milestone).
- Survival inventory and tools (the inventories milestone): break time uses the empty hand or the creative item.
- Fluids, gravity, fire and random ticks (the fluids and portals milestone). Redstone behaviour (the redstone milestones).
- Opening containers (the inventories milestone).

## Design and rules

- A change goes through the event pipeline, applies in the Apply state, then runs neighbour updates depth first with the vanilla chain limit ([events](../design/events.md)).
- A batch has a maximum size for each plugin and tick. A larger one fails fast; the SDK splits it over ticks.
- A batch that crosses regions is split by region and applies at the next tick in the other region. Document this as the limit of one call.
- Changed chunks are marked and saved by the save schedule of the overworld milestone.
- Block behaviours are one module for each family, and no file over 250 lines.

## Shared and reused code

Reuses:

- The dig, place, use item and held slot events of the client events milestone, and `host:blocks` (`orewyn-host`'s `host_blocks.rs`, `orewyn-kernel`'s `worlds/blocks.rs`) with the write path of the temporary worlds milestone, copy-on-write included. Players, plugins and neighbour updates change blocks through this one path.
- `BlockRegistry` and the chunk model of `orewyn-world`, the save schedule in `orewyn-kernel` (`chunks/save.rs`), and the collision shapes of the movement milestone.
- The grid and spreading code of `orewyn-light` for light updates ([ADR-0090](../adr/ADR-0090-the-vanilla-light-engine-and-its-oracle.md)), and its oracle, `crates/orewyn/java/LightOracle.java`, extended with edits.
- The survival checks of the feature code in `orewyn-vanilla-gen` (`features/survive.rs`): support rules have one source.
- `cooper`'s shapes, `blocktext` and `schematic`.

Builds for later:

- A block behaviour library: one engine, one small file or data row for each family, and the coverage table. The fluids and portals milestone (fluids, fire, growth), the redstone and pistons and minecarts milestones (redstone) and the weather and sleep milestone (the remaining blocks) add families to it.
- The neighbour update queue as its own module, for the fluids and portals milestone and the redstone milestone.
- A block case harness: place blocks, act, run a fixed number of ticks, compare states with a table. The fluids and portals milestone uses it, the redstone milestone grows it for circuits, and the redstone test suite milestone fills its expected values with `behaviour-record`.
- The batched section update in `orewyn-edge`, for fluids (the fluids and portals milestone), explosions (the combat milestone) and pistons (the pistons and minecarts milestone).

## Testing

Integration tests assert what a client observes.

- A test client breaks and places; a second client sees it; both survive a restart.
- A sample table of placement cases (stairs, slabs, doors, torches, fences) gives the vanilla states.
- A torch placed in the dark raises block light to vanilla levels; breaking a roof lets sky light in. The light oracle of the overworld milestone checks random edits.
- A plugin cancels a dig, then a place: the world and a second client keep the old block, and the first client gets it back.
- A break finished too early is refused.
- An over-limit batch fails with the reason.

## Benchmarks

- `block-edit`: players who dig and place, and batches of 100 to 100,000 blocks. Curves linear in changed blocks. Memory stays bounded.

## Docs and decisions

- `docs/design/worlds.md` (block changes), `docs/design/events.md`, `docs/design/cooper.md` in orewyn/cooper (placing is built), `docs/guides/plugins.md`, `docs/glossary.md` (block update, shape update).
- Skills: `orewyn-game-logic`, `orewyn-cooper`, `orewyn-provider`.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Every block in the registry can be placed and broken, or is listed with the milestone that adds its behaviour.
- [ ] Light after random edits equals vanilla's.
- [ ] Cancelling a dig or a place keeps the block, and plugins react to each change.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: the behaviour contract, batch limits.
2. Break and place behind the client events. 3. Light updates. 4. Neighbour rules by family. 5. Batches, SDK, kit, docs.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. A coverage table that maps every block to a milestone is a committed test, so a block cannot be forgotten.
