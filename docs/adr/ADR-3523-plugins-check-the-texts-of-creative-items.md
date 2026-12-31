# ADR-3523. Plugins check the texts of the items that a creative client makes

## Context

A creative client sends the components of its items, so it can write any name, lore, book or sign text past the events for signs, books and anvils.

## Decision

- `orewyn:player/creative-text` is raised when a creative client puts or drops a stack with text. It lists every string of the text components of the stored data, inside nested items, entity data and block entity data too. Nothing changes until it is applied.
- A stack is not asked about when the player holds, or recently had leave a slot, a stack of the same item with the same texts.
- `cancel` is closed: a handler that traps or misses its deadline cancels.

## Consequences

- Texts are compared, not the bytes of components, which a client sends back in another encoding than the server stored. A change of style alone is not asked about again.
- The texts that left a slot are remembered for 64 stacks of each player, until they quit. After that a move is asked about again.
- A plugin that moderates sets `closed = true` ([ADR-3521](ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)). Without it, a paused plugin is not asked.
- A component that gains a text under a new key needs that key added to the search.
