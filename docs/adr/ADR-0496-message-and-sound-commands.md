# ADR-0496. The message and sound commands

## Context

Map makers, console scripts and data packs use vanilla's `tellraw`, `title` and `playsound` with text components.

## Decision

- A component is read from its NBT into the neutral `Text` that plugins use. A raw component is never passed on: a client disconnects on one it cannot read.
- A content type or action that `Text` cannot hold (`selector`, `score`, `nbt`, the dialog, page and custom clicks, `show_entity`) is refused with a message. An unknown key is ignored, as vanilla does.
- `title` sends one packet for each part, as vanilla does. A plugin's `title` call sends all three.
- The SNBT reader takes a list of mixed types and wraps items that are no compound under the empty key, as vanilla does.

## Consequences

- A plugin cannot name a command `tellraw`, `title`, `playsound` or `stopsound`.
- `fallback` is ignored, so a client without the key shows the key.
- Tab does not complete sound names or components.
