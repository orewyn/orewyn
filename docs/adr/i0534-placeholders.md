# i0534. Plugins push placeholder values to the host

Status: accepted

## Context

Scoreboards, chat and menus show data of other plugins, but with contracts each pair of plugins must know each other's WIT. Plugin-defined contracts have one provider, and a call into a provider can trap, be busy or take its full deadline each time a text is built.

## Decision

- Two host contracts, `host:placeholders/write` and `host:placeholders/read`. A plugin sets `name` for a player, and the host files it as `<plugin ID>/<name>`, so no plugin can write under the ID of another. Any plugin with the permission reads keys in one batch.
- The owner pushes a value when it changes. A read never calls the owner, so it has no deadline, no trap, no call cycle and no restriction in decide or across scopes.
- A write applies with the other changes of the tick, so what a read sees does not depend on which copy ran first.
- Values are one line of plain text. A value stays until it is changed or cleared, the player leaves, or its plugin is disabled, removed or replaced by a reload.
- The SDK fills `{vendor:plugin/name|fallback}` in a text. A tag for Satchel's `text::markup` is left to Satchel.

## Consequences

- An owner sets its values when a player joins and again after a reload, also for values that nobody reads.
- A value that changes by itself, such as a clock, costs a write each time it changes.
- There are no values without a player and none for players who are offline.
