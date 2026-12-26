# Milestone: advancements

This is the prompt for the advancements milestone. It follows the roadmap entry "Advancements, statistics, recipe book". A seed catalogue records what there is to grow and what you have grown.

Status: planned on 2026-12-21. Advancements are awarded, sent and saved, for the triggers that have a mechanic ([table](../design/progress.md#what-feeds-each-trigger)). Plugins [add their own](../design/progress.md#plugin-advancements). Statistics are counted, sent and saved, apart from those that wait for their mechanics ([design](../design/progress.md#statistics)). The recipe book is built ([design](../design/data-model.md#the-recipe-book)); its recipes unlock by crafting, cooking, `recipe give` and advancement rewards. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the advancements milestone of orewyn, on top of the loot and stations milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: players earn advancements, gather statistics and use the recipe book, in vanilla's formats.

Project context:

- Plugin events report what players do: [client events](client-events.md) has movement, swing, dig, place, use item and held slot, and the milestones from blocks and players to loot and stations add the rest. Recipes work since the inventories milestone.

## Can start

- After the loot and stations milestone. Statistics and the recipe book can start after the combat milestone. Triggers for the dragon, villagers and raids need the End mobs and villagers and raids milestones.

## Scope

In scope:

- Advancements from the vanilla data, with every trigger, rewards and toasts. Plugins can add advancements.
- Statistics, the statistics screen.
- The recipe book: unlock, search state, place recipe.
- `advancements/` and `stats/` files as vanilla writes them.

Out of scope:

- Scoreboard criteria from statistics (weather and sleep, with the `scoreboard` command).
- The mechanics behind some triggers: sleep, lightning, respawn anchors, jukeboxes, the spyglass (weather and sleep). The trigger types are built and tested here; the weather and sleep milestone raises their events.

## Design and rules

- Triggers subscribe to the events that exist; a trigger with no event adds that event, and does not poll.
- Each criterion check is filtered by the host, so a player with all advancements costs near nothing.

## Shared and reused code

Reuses:

- The client events of the client events milestone and the game events of the milestones from blocks and players to loot and stations. Look for an event before you add one.
- The loot conditions of the loot and stations milestone for trigger predicates, and its loot engine for rewards.
- The subscription filters of the host, the recipe data and crafting code of the inventories milestone, the player data files of the movement milestone.
- `orewyn-sdk-test` for the advancement chain and `orewyn-bench` for `triggers`.

Builds for later:

- Statistics as one counter store that others read: weather and sleep (scoreboard criteria, the phantoms' rest timer) and cluster services (player data across instances).
- One reader and writer for vanilla's per-player JSON files: cluster services.
- Trigger types as a table with a small file each and a coverage test: the weather and sleep milestone only adds events.

## Testing

Integration tests assert what a client observes.

- A test client earns a chain of advancements; a table covers every trigger type. Files from vanilla load and save unchanged in meaning.

## Benchmarks

- `triggers`: 1 to 512 active players. Linear.

## Docs and decisions

- `docs/design/data-model.md`, `docs/glossary.md`.
- Skills: `orewyn-game-logic` (custom advancements).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Every vanilla advancement can be earned, apart from a committed list that waits for the weather and sleep milestone.
- [ ] Statistics and recipe book match vanilla.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR for triggers. 2. Statistics. 3. Advancements. 4. Recipe book.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
