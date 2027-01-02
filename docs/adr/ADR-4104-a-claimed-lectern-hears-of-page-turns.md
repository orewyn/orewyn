# ADR-4104. A claimed lectern hears of page turns

## Context

Vanilla's lectern gives a redstone pulse when its book turns to another page. [ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md) lets a plugin claim the hooks of a block, but only the redstone rule of Orewyn heard of a turned page, and that rule leaves for a plugin.

## Decision

- A block can claim `page-turn`. The claim replaces the core's pulse.
- The hook runs when a write of the lectern's block entity opens its book at another page: a reader, a command or a plugin. Pages are compared after they are held to the pages of the book.
- The hook does not say who turned the page.

## Consequences

- The plugin gives the pulse and ends it with `scheduled-tick`.
- Vanilla gives no pulse when a command writes the page. A plugin cannot tell that case apart. A later hook can add who turned the page if that matters.
