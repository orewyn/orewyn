# ADR-0372. Plugin commands take vanilla's values and complete their own words

## Context

Plugins need more kinds of argument, optional arguments, and completions that depend on what was typed, while choices are fixed when a plugin is built ([ADR-0187](ADR-0187-commands-are-declared-in-code.md)).

## Decision

- The grammar has the kinds `decimal`, `duration`, `item`, `world`, `offline_player`, `entity`, `entities` and `block`. The instance reads and checks each value. The client gets vanilla's parser for each, so it marks a wrong word itself, and the instance says vanilla's words for a number or a time.
- An entity arrives as a snapshot: its UUID, type, position and, for a player, its handle. There is no entity handle.
- `[name:kind]` at the end of a pattern may be left out. The instance expands it into one syntax for each length, and the method takes an `Option`.
- A plugin completes an argument with `#[orewyn::suggests]`. The client asks the instance (`minecraft:ask_server`), the kernel raises `orewyn:player/command-suggest` and the plugin answers with `host:display/write` `suggest`. The kernel does not wait. One request for each player waits; a newer one replaces it.
- A name that only Mojang knows is looked up as [ADR-0329](ADR-0329-offline-players-by-name.md) does. The command's event is raised again when the answer is there, and the last 64 answers are kept.
- An answer counts only for the plugin that was asked, at most 100 words of at most 256 bytes are sent, and lookups keep their limit of 8 at once.

## Consequences

A plugin that subscribes to `orewyn:player/command` sees a command that waited for a name twice. An item argument takes no components.
