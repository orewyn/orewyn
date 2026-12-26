# ADR-0094. `host:display` shows styled text to a player, and text crosses as bytes

## Context

Menus, scoreboards and announcements need styled text outside chat, and contract values have no records.

## Decision

- The host package `host:display`, interface `write`, needs the permission `host:display/write`. Calls are queued like every other host request and applied after the plugin calls of a tick, in the order asked. They change no kernel state.
- Styled text crosses as bytes in the text wire form: for each span its style bits, the colour's length (one byte, 0 for none) and bytes, then the text's length (four bytes, little-endian) and bytes. The SDK writes it from its `Text`.
- Each plugin numbers its own boss bars, and the client's bar ID is made from the hash of the plugin ID and the number. The edge remembers which bars the client shows.
- The sidebar has a title and at most 15 lines, sent as the objective `orewyn_sidebar`. The lines cross as one byte list: each line's length (four bytes, little-endian) and its text. A shorter list resets the lines that are gone. The last call wins, whichever plugin made it.
- A team is on one player's client, with a prefix, a suffix, one of the 16 chat colours and members by name. Its client name is the hash of the plugin ID in eight hex digits, `_` and the name. A name is on one team: listing it on another moves it.
- `particle` shows a vanilla particle without options, by name (`minecraft:` may come first), with a centre, a spread and a count of at most 1000. The speed is 0.

## Consequences

- Plugins never share a bar or a team. Bars, sidebar and teams stay when their plugin unloads, until the player leaves.
- A particle name that is unknown or needs options is dropped by the edge with a warning, not refused.
- The wire form is a contract: a change needs a new version of `host:display`.
