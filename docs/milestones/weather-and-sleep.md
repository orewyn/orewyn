# Milestone: weather and sleep

This is the prompt for the weather and sleep milestone. It follows the roadmap entry "Weather, sleep, other mechanics". The seasons set the pace of everything in the garden.

Status: planned on 2026-12-21. In progress: `gamerule` and the game rules of built behaviour are in ([which rules](../design/world-rules.md#which-rules-are-applied)), and so are signs that players write on, dye and wax, discs that go into and out of jukeboxes by hand, name tags on mobs, lecterns ([redstone](../design/redstone.md#lecterns)), books that players write, sign, read and copy, the [world border](../design/world-rules.md#world-border) `worldborder` and the harm outside it, and the rules that turn off player damage, hide debug information and let ender pearls vanish, and those that spread players around the world spawn and keep spectators from generating chunks, and those for limited crafting, command forks and global sounds. Each game rule that Orewyn applies has a test of its effect; the effects of the others are a plugin's ([#258](https://github.com/orewyn/orewyn/issues/258)). The screens of test blocks and test instance blocks are in, with a run of the built-in test and of the block based tests of data packs ([ADR-0431](../adr/ADR-0431-block-based-tests-are-read-from-the-world-folder.md)). Daylight detectors are in ([redstone](../design/redstone.md#daylight-detectors)). Sleep, beds, respawn anchors and the phantom timer are in ([sleeping](../design/world-rules.md#sleeping)), with sleep events for plugins. The advancements for enchanting, brewing, status effects, crossbows, falls, wind bursts, honey slides, kills, built golems and withers, smithing trims and smoked hives are earned ([progress](../design/progress.md#what-feeds-each-trigger)). A compass used on a lodestone points there, and a recovery compass at the last death ([ADR-0512](../adr/ADR-0512-compasses-point-at-lodestones.md)). The totem of undying saves a player ([ADR-0488](../adr/ADR-0488-the-totem-of-undying.md)). The `tag` command and the selector `tag=` are in ([ADR-0514](../adr/ADR-0514-tags-are-kept-beside-the-entities.md)). `save-all`, `save-off`, `save-on`, `setidletimeout` and `defaultgamemode` are in ([ADR-0495](../adr/ADR-0495-the-save-and-settings-commands.md)). So are `tellraw`, `title`, `playsound` and `stopsound` ([ADR-0496](../adr/ADR-0496-message-and-sound-commands.md)), and `place` ([ADR-0513](../adr/ADR-0513-the-place-command.md)), which brings the entities of its pieces ([ADR-0546](../adr/ADR-0546-placed-pieces-bring-their-entities.md)). Maps are kept and shown with their markers and in item frames, and drawing the land on them is a plugin's ([ADR-0687](../adr/ADR-0687-the-core-keeps-and-shows-maps.md)). Weather is in: the cycle, `weather`, snow, ice, rain on blocks and burning players, and lightning with what it does ([weather](../design/world-rules.md#weather)). Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts). Goat horns can be blown and spyglasses looked through ([#1336](https://github.com/orewyn/orewyn/issues/1336)).

---

You are a senior Rust engineer. You build the weather and sleep milestone of Orewyn, on top of the advancements milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: nothing in vanilla survival is missing.

Project context:

- Earlier milestones deferred weather effects, beds, maps and other parts to here. The chat and commands milestone has the `time` command, combat has difficulty and keep-inventory, hostile mobs has mobs that burn at sunrise and a weather hook, and villagers and raids has villager schedules: they use the world time and day cycle of chat and commands.

## Can start

- After the advancements milestone. Weather can start after chat and commands.

## Scope

In scope:

- Weather, lightning, snow layers and freezing, and their effects on mobs, fire and farms.
- Sleep, beds, respawn anchors, phantoms' rest timer.
- Game rules, difficulty, world border.
- Maps (also those that cartographers sell since villagers and raids), sign editing, books, banners, jukeboxes, fireworks, spyglass, the remaining items.
- The blocks that the redstone milestones left: daylight detectors, lightning rods, lecterns and jukeboxes with their signals.
- The events for the advancements that the advancements milestone listed as waiting.
- A vanilla feature audit: a table of every item, block, entity, command and game rule with its state. Every open line is built here or listed for the owner.

Out of scope:

- Anything the owner moves out after the audit.
- The vanilla commands that were still missing on 2026-12-27, functions and command blocks: [plugins bring them](../design/core.md#the-line) ([#2067](https://github.com/orewyn/orewyn/issues/2067)). The SDK gets [the calls they need](../guides/sdk/vanilla-commands.md).

## Design and rules

- Time, weather, game rules and the border are per world, saved in the files where the current vanilla version keeps them. Check which: 26.4.1 already keeps the seed outside `level.dat`, in `data/minecraft/`.
- Sleeping follows the sleeping percentage rule across all regions of a world, as one global task.

## Shared and reused code

Reuses:

- The coverage tables of breaking and placing (blocks) and passive mobs (entities), and the coverage check of the redstone test suite. The audit adds items, commands and game rules to the same form.
- The command registry of the chat and commands milestone and the operator query of [client events](client-events.md) for command levels.
- The events of the client events milestone (use item, held slot, place) for books, maps, the spyglass and fireworks; the menus of that milestone do not cover sign and book editing.
- The global task of the kernel for the sleep vote, `WorldFolder` in `orewyn-anvil` for the saved files, `host:blocks/read` for map drawing.
- The signal module and dispense table of the redstone milestones, and the statistics store of advancements for the rest timer.

Builds for later:

- The audit as a committed table with a test: the stable release runs it again for a new Java version.
- One typed game rule registry (name, type, default, change event) that the `gamerule` command, config and plugins read.
- World time and weather as host services with events, for minigame plugins and for the performance pass's survival scenario.

## Testing

Integration tests assert what a client observes.

- A night is skipped when players sleep; lightning turns a creeper; a map draws the land; each game rule changes its behaviour.

## Benchmarks

- `weather` on many loaded chunks. Linear.

## Docs and decisions

- `docs/design/worlds.md`, `docs/guides/worlds.md`, the audit table.
- Skills: `orewyn-game-logic` (time, weather, sleep events).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] The audit table has no open line without an owner decision.
- [ ] Every vanilla advancement can be earned; the waiting list of the advancements milestone is empty.
- [ ] A survival game can be played from start to the dragon with no missing mechanic.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. The audit, first. 2. Weather. 3. Sleep. 4. Rules, border, commands. 5. The rest.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The audit is added because "other mechanics" has no limit otherwise. It should be run early and shown to the owner.
