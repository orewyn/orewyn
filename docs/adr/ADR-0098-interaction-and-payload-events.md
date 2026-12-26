# ADR-0098. Plugins see swings, digs, uses, held slots and payloads as events

## Context

A plugin must see what a client does with its hands and channels, and stop what can be stopped.

## Decision

- The events `orewyn:player/swing`, `dig`, `use-on-block`, `use-item`, `held-slot` and `payload` are [client events](ADR-0103-client-events.md).
- `dig` and `use-on-block` have a veto field, `cancel`, that fails open. A cancelled event reaches no react handler.
- How a block change is applied and acknowledged is [ADR-0147](ADR-0147-block-changes-apply-in-the-kernel.md)'s rule.
- `dig` reports start, abort and finish. Dropping and swapping items raise no `dig`. `swing` names no hand, because the 26.4 packet names none.
- `payload` carries every play-state channel with its bytes, at most 32767, `minecraft:register` and `minecraft:brand` included. `host:clients/read` keeps the values from configuration.
- A held slot outside 0 to 8 is dropped at the edge.

## Consequences

Event values are what the client claims. Payloads fill the shared action queue.
