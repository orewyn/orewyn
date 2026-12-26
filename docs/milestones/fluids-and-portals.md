# Milestone: fluids and portals

This is the prompt for the fluids and portals milestone. It follows the roadmap entry "Fluids, gravity blocks, fire, random ticks". An irrigation ditch carries water where it must go: now the world changes by itself.

Status: planned on 2026-12-21. Partly built: the scheduled tick queue and the random tick dispatcher ([ADR-0188](../adr/ADR-0188-scheduled-and-random-ticks.md)). The block behaviour interface has fluid ticks, item use, falls and cancellable block events ([ADR-0209](../adr/ADR-0209-block-events-and-fluid-ticks.md)). Blocks fall ([ADR-0229](../adr/ADR-0229-falling-blocks.md)). Fire and lava's fire are built ([ADR-0225](../adr/ADR-0225-fire-follows-vanilla-rules.md)). Nether and end portals are built ([ADR-0228](../adr/ADR-0228-portals-travel-in-the-kernel.md)): worlds that share a save are linked and the `nether` and `end` keys of an overworld link others. A plugin can cancel a travel or change its target ([ADR-0244](../adr/ADR-0244-plugins-decide-portal-travel.md)). Water, lava, buckets, sponges and bubble columns are built ([ADR-0210](../adr/ADR-0210-vanilla-water-and-lava.md)), with the benchmark `fluid-flood`. Water and lava wash powder snow away, and a burning player or arrow melts it and goes out. Growth and decay use the ticks ([ADR-0213](../adr/ADR-0213-growth-and-decay.md)) and have the benchmark `random-tick`; `scheduled-tick` is not written. A recording of a world that floods, burns, grows and drops sand replays to the same state (`crates/orewyn/tests/it/replay/world.rs`). Written before the milestones under it were built: check it against what they built, and against the [roadmap](../design/roadmap.md), before you start.

---

You are a senior Rust engineer. You build the fluids and portals milestone of orewyn, on top of the inventories milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: water and lava flow, sand falls, fire spreads, crops grow and portals carry players between dimensions, as in vanilla.

Project context:

- The breaking and placing milestone built neighbour updates and made the dig and place events of [client events](client-events.md) decide real changes. The use item event of the client events milestone covers buckets and flint and steel. Chunks keep scheduled ticks unchanged since the overworld milestone.
- Falling blocks are entities in vanilla and the entity framework is the entities milestone.
- [nether](nether.md) and [the end](the-end.md) left travel through portals to a later milestone.

## Can start

- After the breaking and placing milestone. Buckets and flint and steel as survival items need the inventories milestone. Portals also need the Nether and End milestones, and the structures milestone for the end portal in strongholds.

## Scope

In scope:

- Scheduled block and fluid ticks in vanilla order, saved in chunk data.
- Random ticks with the `random-tick-speed` setting.
- Water and lava: flow, sources, mixing, waterlogging, buckets.
- Gravity blocks, with a minimum falling-block entity.
- Fire: spread, burn out, flint and steel.
- Growth and decay: crops, saplings (with the tree features of the overworld milestone), grass and mycelium spread, leaf decay, ice and snow melting, copper ageing.
- Nether portals: lighting, the frame rule, search and creation in the other world, the 8 to 1 scale. End portals, and the way back through an exit portal block; the dragon fight places that portal (the End mobs milestone).
- World links in config that pair an overworld with its Nether and End.

Out of scope:

- Damage from fire, lava and falling blocks (the combat milestone). Explosions (the combat milestone). Weather (the weather and sleep milestone). Redstone (the redstone milestones).

## Design and rules

- Scheduled ticks sort as vanilla sorts them (time, priority, order added). The order is part of Tier 1 and of determinism.
- Random tick positions come from a seeded generator for each chunk and tick, so a replay matches. They do not equal vanilla's sequence, which also depends on load order; the behaviour is the same.
- Only chunks within the simulation distance tick. A tick queue has vanilla's limit on the number of ticks, never a limit on time, so a replay matches; the rest carries to the next tick and is logged.
- Portal travel is a world change (`respawn`) through the world move of `host:worlds/manage`, which gains an arrival position (today a player arrives at the spawn point). The portal search keeps an index of portal blocks in chunk data.

## Shared and reused code

Reuses:

- The block behaviour library, neighbour update queue, batched section updates and block case harness of the breaking and placing milestone. Fluids, fire, growth and gravity are families in the library, not new engines.
- `vanilla:physics` and the player visibility code of the movement milestone, for the falling block.
- The tree features of `orewyn-vanilla-gen` (`features`), for saplings.
- The scheduled ticks that `orewyn-world` keeps in a chunk's opaque part and `orewyn-anvil` writes back (`convert/extras.rs`): they become typed data, and the rest stays opaque.
- The world move of [ADR-0032](../adr/ADR-0032-respawn-sequence-for-a-world-change.md), and the replay harness of `orewyn` (`tests/common/replays.rs`).

Builds for later:

- A scheduled tick queue as its own module, with vanilla's order and priorities: redstone (the redstone milestone), pistons and observers (the pistons and minecarts milestone).
- A random tick dispatcher with a seeded generator for each chunk: weather, snow and freezing (the weather and sleep milestone).
- The portal block index as the first kind of point of interest, so that the villagers and raids milestone grows it into the general index.
- World links and a move with an arrival position, for the End gateways (the End mobs milestone).

[villagers and raids](villagers-and-raids.md) replaces the portal index with its point of interest index. Read that prompt first and use the vanilla POI file format from the start.

## Testing

Integration tests assert what a client observes.

- Water poured on a flat floor makes the vanilla shape after each tick; lava and water make cobblestone, stone and obsidian as vanilla.
- Sand falls and lands. A fire on wool burns out.
- A wheat crop matures with a high tick speed. A sapling grows a tree.
- A player lights a portal, travels, and returns to the same portal.
- A plugin cancels a bucket use; no water appears.
- A replay gives the same world.

## Benchmarks

- `fluid-flood`, `random-tick` (loaded chunks) and `scheduled-tick`. Curves linear.

## Docs and decisions

- `docs/design/worlds.md` (ticks, world links), `docs/guides/worlds.md`, `docs/glossary.md` (scheduled tick, random tick).
- Skills: `orewyn-game-logic` (events for flow, spread, growth and portal use).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Fluid, gravity, fire and growth cases match vanilla.
- [ ] Portals connect linked worlds both ways.
- [ ] Scheduled ticks from a vanilla save run in orewyn.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: tick order, the portal index, world links. 2. Scheduled ticks. 3. Fluids. 4. Gravity and fire. 5. Random ticks and growth. 6. Portals.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. Portals are placed here. No roadmap entry had them, the Nether milestone named the blocks and players milestones as the likely home, and they need fire (Nether) and block placing (End).
2. A minimum falling-block entity is built here, and the entities milestone folds it into the framework.
