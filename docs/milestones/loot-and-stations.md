# Milestone: loot and stations

This is the prompt for the loot and stations milestone. It follows the roadmap entry "Loot tables, enchanting, anvils, smithing, brewing". The harvest is what the season's work gives back.

Status: planned on 2026-12-21. The loot engine and the plugin edits are built ([loot](../design/loot.md)); containers with a loot table are filled when opened, and broken blocks drop their loot, also those that a water bucket pours over (#1373). The enchanting table offers and applies vanilla's enchantments (#662); the enchantments of a fight, tools, curses, movement, breathing, bows, tridents, maces and spears work (#663 to #667, #704, #751), and the other effects follow in #669. Smithing with trims is built (#747); the grindstone and loom are built (#1221), and so is the anvil (#1222). Brewing stands brew every vanilla recipe (#250), and potions are drunk (#790) and thrown (#645). Fishing works (#1057). Mobs roll nothing yet. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the loot and stations milestone of orewyn, on top of the fast redstone milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: chests, mobs, blocks and fishing give vanilla loot, and players enchant, repair, upgrade and brew.

Project context:

- The structures milestone left loot table references in chests; check that the loot seed is kept too. The mobs of the entities and mobs milestones use fixed drop lists. Block drops are simple since the inventories and entities milestones. The combat milestone has the enchantment damage stage and the effects; Nether mobs reads the barter table and villagers and raids the trade data.

## Can start

- After the combat milestone for effects and the inventories milestone for inventories. The loot engine can start after the inventories milestone. Structure chests need the structures milestone, fishing needs the entities milestone, and moving the mob, barter and trade lists needs the milestones from passive mobs to villagers and raids.

## Scope

In scope:

- The loot table engine from the vanilla data: pools, conditions, functions, contexts (built). Plugins can add and change tables through an event (built: `orewyn:loot/load`, [ADR-0246](../adr/ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).
- Replace every fixed drop list and empty structure chest. Fishing.
- Enchanting table, enchantments and all their effects, the grindstone, the anvil, smithing with trims, brewing stands and potions, the loom.
- Villager and barter tables move to the engine.

Out of scope:

- Data packs other than vanilla's. They come later, on the engines built here ([ADR-0708](../adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)).

## Design and rules

- Random sequences follow vanilla (named sequences saved in the world), so a seed gives vanilla loot.
- Enchantment effects are data driven in the current version: read the data, do not list effects in code.

## Shared and reused code

Reuses:

- The containers, click handling and recipe code of the inventories milestone for each station. The plugin menus of [client events](client-events.md) never move items, so a station is not built on them.
- `orewyn_vanilla_gen::random` for Java's random sources, and the predicate and number provider readers of `orewyn_vanilla_gen::features` where the formats agree; move the common part to a shared module.
- The data that `cargo xtask extract-data` writes, and expected loot from vanilla.
- The damage stages and effects of the combat milestone, the item transfer and dispense table of pistons and minecarts.

Builds for later:

- A loot crate with no plugin or kernel dependency: context, conditions, functions, number providers. The advancements milestone uses it for rewards and shares its conditions with the advancement triggers; the weather and sleep milestone uses it for the `loot` command and predicates.
- One enchantment effect engine that reads the data, with a coverage test for each effect type.
- One station module (inputs, result, cost, take), with a small file for each station.

## Testing

Integration tests assert what a client observes.

- For fixed seeds, chests in a village, a stronghold and an end city hold vanilla's items.
- Each enchantment has a test of its effect. Each potion brews.

## Benchmarks

- `loot` (tables for each tick) and `brewing`.

## Docs and decisions

- `docs/design/worlds.md`, a new loot section in the design, `docs/glossary.md` (loot table).
- Skills: `orewyn-game-logic` (loot events).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] No `ponytail:` fixed drop list is left.
- [ ] Structure loot matches vanilla for the test seeds.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: random sequences, the event. 2. Loot engine. 3. Replace lists. 4. Enchanting. 5. Stations and brewing.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
