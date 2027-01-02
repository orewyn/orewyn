# ADR-3655. `give-owned` reserves what a full inventory drops

## Context

Vanilla's `/give` and advancement rewards drop what does not fit with the receiving player as its owner and no pickup delay. `give` of `host:inventory/write` decides the drop alone and does not say what did not fit, so a plugin cannot do that itself ([ADR-3651](ADR-3651-the-owner-of-an-item-limits-who-picks-it-up.md)).

## Decision

- `host:inventory/write` gets `give-owned`, and the SDK `give_items_owned`. What does not fit is thrown as `give` throws it, with the player as its owner and no pickup delay.
- `give` and `give_items` stay as they are.
- It is a function of its own, not an argument of `give`, so that no built plugin and no plugin source changes.

## Consequences

- A plugin that gives a reward or runs a command as vanilla's does calls `give-owned`.
- The plugin still does not learn how much did not fit.
