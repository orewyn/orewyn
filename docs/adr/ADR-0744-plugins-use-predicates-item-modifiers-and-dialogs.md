# ADR-0744. Plugins test predicates, apply item modifiers and show dialogs by their ID

## Context

[ADR-0737](ADR-0737-plugins-read-pack-files-and-get-function-values.md) lets a plugin read the files of data packs, but a plugin that provides `execute`, `item` or `dialog` cannot use a predicate, an item modifier or a dialog of them. The client has only the dialogs of vanilla's registry, and [ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md) reads no registry that a client gets when it joins.

## Decision

- `host:loot/tables` gets `test` and `modify`, under `host:loot/write`. Both take a predicate or item modifier by its ID, vanilla's or a pack's, and the context of `roll-with`. Both only read, so decide may call them. A condition on a block reads the loaded blocks around the origin of the context.
- `modify` takes and gives packed stacks and changes nothing in the world. A component that the modifier leaves alone keeps its NBT.
- `host:dialogs/write` gets `show-named`. A dialog of a pack is sent inline, with each dialog of a pack that it names put in its place. A dialog of vanilla's registry is sent by its number.
- A dialog file is at most 256 KiB, holds at most 32 dialogs 4 deep and needs a `type` and a `title`. The client checks the rest, as for a dialog in a sign.

## Consequences

- Dialogs of packs that lead back to each other cannot be shown. A tag of dialogs that a pack adds cannot be named. Sending the dialogs of packs in the registry at join would lift both, and needs a record that amends ADR-0708.
- A dialog file that the client cannot read disconnects the player who is shown it.
- No button of a dialog shown by its ID answers the plugin.
- The facts of an entity in a test are those that `roll-with` takes.
- A named file is parsed for each call.
