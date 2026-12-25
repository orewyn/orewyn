# i1249. The message and sound commands

Status: accepted

## Context

Map makers, console scripts and data packs show messages and titles with `tellraw` and `title` and play sounds with `playsound`. Plugins could already do all of it through `host:display`. What was missing were vanilla's commands and a reader for the text components they take.

## Decision

- A component is read from its NBT into the neutral `Text` that plugins use, so the edge sends it like any other. A raw component is never passed on: a client disconnects on one it cannot read.
- What `Text` cannot hold (`selector`, `score`, `nbt`, the dialog, page and custom clicks, `show_entity`) is not guessed at. A content type or action is refused with a message; an unknown key is ignored, as vanilla ignores it.
- `title` sends one packet for each part, as vanilla does. A plugin's `title` call still sends all three.
- The SNBT reader takes a list of mixed types and wraps the items that are no compound under the empty key, as vanilla does. `["",{...}]` is the usual way to write a component.

## Consequences

- A plugin can no longer name a command `tellraw`, `title`, `playsound` or `stopsound`.
- `fallback` is ignored, so a client without the key shows the key. Upgrade path: a `fallback` field in `Text`'s translated content.
- Tab does not complete sound names or components. Upgrade path: argument kinds of their own, as vanilla's.
