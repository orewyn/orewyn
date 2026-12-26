# ADR-0495. The save and settings commands

## Context

Admins and scripts use vanilla's `save-off`, `save-all flush`, `save-on`, `setidletimeout` and `defaultgamemode`.

## Decision

- The commands have vanilla's names, levels and messages.
- `save-all` saves on the tick before the next command runs, so `flush` is taken and changes nothing.
- `save-off`, `save-on`, `setidletimeout` and `defaultgamemode` change the live settings ([ADR-0317](ADR-0317-change-settings-and-rules-while-running.md)). The value lasts until the instance stops; vanilla writes the last two to disk.
- A game instance has no `setidletimeout`: its proxy holds the players' connections and the key.

## Consequences

`save-all` holds the tick while it writes.
