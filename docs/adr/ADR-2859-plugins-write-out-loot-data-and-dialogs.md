# ADR-2859. Plugins write out loot tables, item modifiers and dialogs

## Context

Vanilla's `loot`, `item modify` and `dialog` take an ID or the value itself. A plugin that provides them could name only what a pack or vanilla holds ([ADR-0749](ADR-0749-plugins-use-predicates-item-modifiers-and-dialogs.md)).

## Decision

- Where `host:loot/tables.roll`, `roll-with`, `roll-fishing` and `modify` and `host:dialogs/write.show-named` take an ID, they also take the value written out as SNBT or JSON. A text that starts with `{` or `[` is written out, which no ID does. No signature changes. The text is at most 64 KiB.
- A written table or item modifier is read by the readers of pack files, which name an unknown key or value. It may name the others. Without a `random_sequence`, a written table draws from the plugin's sequence `minecraft:loot`, and a written modifier from `minecraft:item_modifier`.
- A written dialog is checked against the form of the client's codec before it is sent, with its items read as an item argument of a command is. It leads to the dialogs of packs as a pack's dialog does.

## Consequences

- The form of a dialog follows the client's codec and is updated with the game version. It refuses a key that it does not name, and the `score`, `selector`, `nbt` and `object` text contents.
- The dialog files of packs are still not checked beyond `type` and `title`.
- A written value is parsed for each call.
- `execute if predicate` with a written predicate is not covered.
