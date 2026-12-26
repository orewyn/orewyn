# ADR-0378. Plugins push placeholder values to the host

## Context

Scoreboards, chat and menus show data of other plugins. A contract call to a provider for each text can trap, be busy or take its full deadline.

## Decision

- Two host contracts, `host:placeholders/write` and `host:placeholders/read`. A plugin sets `name` for a player, and the host files it as `<plugin ID>/<name>`, so no plugin can write under the ID of another. Any plugin with the permission reads keys in one batch.
- The owner pushes a value when it changes. A read never calls the owner, so it has no deadline, trap or call cycle and works in decide.
- A write applies with the other changes of the tick, so what a read sees does not depend on which plugin ran first.
- Values are one line of plain text. A value stays until it is changed or cleared, the player leaves, or its plugin is disabled, removed or replaced by a reload.
- The SDK fills `{vendor:plugin/name|fallback}` in a text.

## Consequences

An owner sets its values when a player joins and again after a reload, also for values that nobody reads. A value that changes by itself costs a write each time. There are no values without a player and none for players who are offline.
