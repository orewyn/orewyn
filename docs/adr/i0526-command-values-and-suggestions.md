# i0526. Plugin commands take vanilla's values and complete their own words

Status: accepted

## Context

Issue [#526](https://github.com/orewyn/orewyn/issues/526) asks for more kinds of argument, optional arguments and completions that depend on what was typed. Choices are fixed when a plugin is built ([ADR 0280](0280-commands-are-declared-in-code.md)), so a plugin cannot complete its warps or homes. A plugin has no reference to an entity that it did not spawn.

## Decision

- The grammar has the kinds `decimal`, `duration`, `item`, `world` and `offline_player`, and a plugin may also take `entity`, `entities`, `block` and `item`. The instance reads and checks each value. The client gets vanilla's parser for each, so it marks a wrong word itself, and the server says vanilla's words for a number or a time.
- An entity arrives as a snapshot: its UUID, type, position and, for a player, its handle. There is no entity handle to give.
- `[name:kind]` at the end of a pattern may be left out. The instance expands it into one syntax for each length, and the method takes an `Option`.
- A plugin completes an argument with `#[orewyn::suggests]`. The client asks the server (`minecraft:ask_server`), the kernel raises `orewyn:player/command-suggest` and the plugin answers with `host:display/write` `suggest`. It is an event and an answer, as every call into a plugin is, not a call that the kernel waits for. One request for each player waits; a newer one replaces it.
- A name that only Mojang knows is looked up as [ADR i0426](i0426-offline-players-by-name.md) does. The command's event is raised again when the answer is there, and the last 64 answers are kept.

## Consequences

The security questions ([standards](../design/security.md)): the new input is one host import behind `host:display/write`. An answer counts only for the plugin that was asked, at most 100 words of at most 256 bytes are sent, and the number of waiting requests is the number of players. Lookups keep their limit of 8 at once. There is no new listener, file reader or config key.

A plugin that subscribes to `orewyn:player/command` sees a command that waited for a name twice. An item argument takes no components.
