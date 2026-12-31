# ADR-3522. Plugins check the names typed at anvils, and an anvil makes nothing until they have answered

## Context

The name that a player types at an anvil reaches others on dropped items, name tags, container titles and in chat. A moderation plugin must see it first, and a check that fails must not let it through.

## Decision

- `orewyn:player/rename-item` is raised for a name typed at an anvil, with `cancel` and `name`.
- While the answer is out, the anvil offers no result. A cancel keeps the name that the anvil had.
- One event of a player is open at a time. A name typed meanwhile is asked about after the answer, and only the last one.
- `cancel` is closed: a timeout or a trap of a plugin that decides it counts as a cancel.
- A name of a plugin that is longer than 50 characters is refused like a cancel.

## Consequences

- With a watching plugin, the result shows one answer later than without.
- A plugin that only sets `name` and fails lets the typed name pass. It declares `cancel` to prevent that.
- A plugin that is paused gets no call, so nothing refuses the name for it.
