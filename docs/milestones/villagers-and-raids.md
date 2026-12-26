# Milestone: villagers and raids

This is the prompt for the villagers and raids milestone. It follows the roadmap entry "Villagers, trading, raids". A market garden grows things to sell.

Status: planned on 2026-12-21. Step 1, the POI index, is built ([ADR i0228](../adr/i0228-one-index-of-points-of-interest.md)); trading with vanilla's offers is built ([#1283](https://github.com/orewyn/orewyn/issues/1283), [ADR i1283](../adr/i1283-villager-offers-stay-in-the-entity-nbt.md)); the rest is not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the villagers and raids milestone of orewyn, on top of the End mobs milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: villages live: villagers work, sleep, breed and trade with vanilla prices, and raids come.

Project context:

- The structures milestone builds villages; the mob AI milestone has brains; the fluids and portals milestone built portals on vanilla's POI files. The chunks of a world are owned by the world, so the POI index is too.

## Can start

- After the passive mobs and hostile mobs milestones; the raid bar needs the boss module of Nether mobs. The trade screen needs the inventories milestone.
- Step 1, the POI index, needs only the fluids and portals milestone and should start early: bees and cats in passive mobs wait for it.
- Schedules follow the time of the world, and the running day cycle of the chat and commands milestone.

## Scope

In scope:

- Points of interest: the general index, read and written in vanilla's POI files. It replaces the portal index of the fluids and portals milestone.
- Villager professions, levels, schedules, gossip, reputation, breeding, golem spawning.
- Trading from the vanilla trade data, with demand and restock. The wandering trader.
- Zombie villager curing.
- Patrols, raid omen, raid waves, the boss bar, the hero effect.

Out of scope:

- Sleep skipping the night (weather and sleep). Maps sold by cartographers show blank until the weather and sleep milestone builds maps: mark it `ponytail:`. Trades that need loot functions (enchanted books and gear) wait for the loot and stations milestone: mark them `ponytail:`.

## Design and rules

- Each region owns the POI index of its sections, and a claim applies at once in that region, as in vanilla. A claim that waits for the next tick at a border would be Tier 2 ([parity](../design/parity.md)). Declare the POI search and raid radius and test them against the region merge buffer ([ADR 0065](../adr/0065-region-merge-split-and-keys.md)).
- Villager AI is the heaviest brain. Measure a village of 100 villagers early.

## Shared and reused code

Reuse:

- The mob engine (brains, schedules, sensors) and mob test harness of the mob AI milestone, and the behaviour library of the passive mobs milestone (breeding, growth). Villagers, wandering traders and trader llamas are one small module each; professions are data.
- The zombie and illager families and the conversion behaviour of the hostile mobs milestone, iron golems of passive mobs, and the boss bar module of Nether mobs.
- The inventory clicks and item stacks of the inventories milestone for the trade screen. The menus of [client events](client-events.md) never move items, so they do not fit trading.
- The region file code of `orewyn-anvil` for POI files.

Build for later milestones:

- One point of interest index with a documented query API: bees and cats (passive mobs), Nether portals (it replaces the index of the fluids and portals milestone), lightning rods, lodestones and sleep (weather and sleep).
- The trade table reader behind one function, so the loot and stations milestone moves it to the loot engine.

## Testing

Integration tests assert what a client observes.

- A villager claims a workstation, restocks and trades; the price drops after a cure.
- A raid starts, runs its waves and ends.
- A vanilla village save keeps professions and trades.

## Benchmarks

- `village`: 10 to 1,000 villagers. Curves linear.

## Docs and decisions

- `docs/design/ai.md`, `docs/guides/worlds.md` (POI files), `docs/glossary.md` (point of interest).
- Skills: `orewyn-game-logic` (trade and raid events).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Trading, breeding and raids work as vanilla.
- [ ] Every mob type in the registry has its plugin and test. The coverage table has only types that are not mobs left open, each with its later milestone (minecarts: pistons and minecarts; fishing bobber: loot and stations; lightning: weather and sleep).
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR for POI. 2. Brains and schedules. 3. Trading. 4. Raids.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
