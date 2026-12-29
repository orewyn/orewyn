# ADR-2541. Plugins reach containers without a screen

## Context

Plugins reached only the containers with a screen ([ADR-0820](ADR-0820-plugins-run-block-entities.md), [#1692](https://github.com/orewyn/orewyn/issues/1692)). Vanilla's hopper also feeds jukeboxes, shelves, chiseled bookshelves, decorated pots and composters, so a plugin that runs hoppers missed them ([#2541](https://github.com/orewyn/orewyn/issues/2541)).

## Decision

- `host:inventory` and the container calls of a block hook take a jukebox, a shelf, a chiseled bookshelf, a decorated pot, a campfire and a composter. No call changes its signature.
- A write does what the block does with its content: a song starts or stops, food starts to cook, and viewers see the items.
- A composter is a container of one slot. It holds bone meal when it is ready. An item written to it is composted by the composter's provider, so the core decides no rule of composting.
- The core limits only the count: a slot of a jukebox, a chiseled bookshelf or a campfire holds one item. The plugin decides which items go where, as for a furnace.

## Consequences

- A block hook composts after its call, because the provider may be the plugin that is being called. It takes one item for each composter in a call.
- An item that a composter does not take at the time it is composted drops at the composter.
- A plugin can put an item into a block where no player can, such as a stone into a jukebox.
