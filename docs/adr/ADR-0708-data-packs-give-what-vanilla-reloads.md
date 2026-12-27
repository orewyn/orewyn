# ADR-0708. Data packs give the core what vanilla reloads

## Context

Worlds of vanilla servers bring data packs, and what orewyn does not read of them must not be ignored without a word. The engines for tags, recipes, loot, predicates and advancements are the core's and already read vanilla's JSON, while the content of vanilla survival is not ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)).

## Decision

- The core reads from data packs what vanilla's `/reload` reads: tags, recipes, loot tables, predicates, item modifiers, advancements, structures and, as long as the core runs them, functions. It also keeps reading what jigsaw blocks and game tests need ([ADR-0461](ADR-0461-jigsaw-blocks-read-the-data-packs.md), [ADR-0431](ADR-0431-block-based-tests-are-read-from-the-world-folder.md)).
- The core reads no dimensions, dimension types, world presets, biomes or other world generation from a pack, and no entries of the other registries that a client gets when it joins, such as enchantments and damage types.
- One loader finds and orders the packs for every reader. The packs are those of the default world's folder and hold for the whole instance. A pack has a `pack.mcmeta`. The order is the list of enabled packs in `level.dat`, and a pack in its list of disabled ones is not read. A pack in neither list comes after the others, by name. The filter and the overlays of `pack.mcmeta` apply as in vanilla. A pack that needs a feature flag is left out, with a warning.
- A later pack wins over an earlier one, and every pack wins over the vanilla data. Tags add up unless they say `replace`. The edits of plugins lie on top of the packs, and what a plugin reads as the table without edits is that of the packs.
- A pack may replace a file of the `minecraft` namespace, advancements too, because an admin installed it.
- Files of packs are read as strictly as vanilla's data ([ADR-0124](ADR-0124-loot-data-is-read-strictly.md)), but a broken one does not stop the start: it is named in the log and left out, and the file that it replaces does not come back.
- The start warns once for each pack that holds something the core does not read, and names the kinds.
- A plugin can read any file of the packs in this order through a host contract with its own permission, also the kinds that the core does not read. So a generator plugin can take world generation from packs, and a command plugin functions and dialogs.
- A reload reads everything beside the ticks and swaps it in at the end of one. If it fails as a whole, the old content stays.
- Pack files are untrusted input. Each file, all files together and the number of files of a pack are bounded, as they are for functions ([ADR-0515](ADR-0515-functions-run-from-a-stack.md)).

## Consequences

- A pack with custom enchantments, dimensions or biomes works only in part.
- A pack that is disabled in `level.dat`, or has no `pack.mcmeta`, no longer gives functions, tests, pools or structures.
- Switching off a part of vanilla survival does not switch off what packs give to its engine.
- A data pack for another game version can lose files, because a key that is not known is an error.
