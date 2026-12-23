# Advancements and statistics

`orewyn_vanilla::progress` is the core of [milestone 0.5.1](../milestones/0.5.1.md) ([ADR 0180](../adr/0180-the-orewyn-progress-crate.md)). The kernel does not feed it yet, no packet is sent and no file is stored by a running instance.

## Parts

- **Catalogue**: every advancement, loaded once from `data/vanilla/` or built from the JSON of plugins: the tree, criteria, requirements, rewards, display data and positions ([ADR 0184](../adr/0184-siblings-are-laid-out-in-identifier-order.md)). It is immutable and shared.
- **Progress**: one player's criteria with their times. `handle` takes a trigger event, `grant` and `revoke` serve commands, and `take_update` gives the client's changes: what became visible or hidden, and the progress of visible advancements.
- **Stats**: counters by type and key, with the changes since the client last asked.

## Triggers

A trigger event is a `Trigger` and a tree of facts ([ADR 0181](../adr/0181-triggers-as-a-table-with-three-valued-conditions.md)). Each file in `trigger/types/` names the facts of its trigger. A fact that is missing leaves a condition undecided; it is never guessed. Criteria are indexed by the subject of the event ([ADR 0182](../adr/0182-criteria-are-indexed-by-subject.md)).

Not checked yet: the item component predicates in `crates/orewyn-vanilla/tests/progress/unsupported.txt`. Because of them four vanilla advancements cannot be earned: `adventure/play_jukebox_in_meadows`, `adventure/voluntary_exile`, `husbandry/repair_wolf_armor` and `husbandry/silk_touch_nest`.

## Visibility

As vanilla: an advancement with a display is shown when it or a descendant is done, or when a done one is among its two nearest ancestors, unless it is hidden. A tree with no display, such as the recipe advancements, is never sent.

## Player files

The formats of vanilla's `advancements/<uuid>.json` and `stats/<uuid>.json` ([ADR 0183](../adr/0183-player-files-keep-what-they-do-not-understand.md)). Times are `yyyy-MM-dd HH:mm:ss Z` and come from the caller, so a replay writes the same file.

## Performance

`cargo bench -p orewyn-vanilla --bench dispatch` measures dispatch of four events for each of 1 to 512 players. It grows linearly. It has not been compared with a Java server.

## Left for later

The kernel's events, plugin-added advancements through the SDK, packets, rewards (experience, loot, recipes, functions), storage of the files, the recipe book, and a `triggers` scenario in `orewyn-bench`.
