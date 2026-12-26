# ADR-0396. Minecart kinds are typed, and carts with slots are places of the transfer module

## Context

Chest, hopper, furnace and TNT minecarts add state to carts ([ADR-0395](ADR-0395-minecarts.md)). Hoppers move items into and out of them, and players open them.

## Decision

- A cart states its kind as `CartKind`, with the state of that kind in its variant. There are no entity components and no untyped data for it.
- A cart with slots is a place of `kernel::inventory::transfer` ([ADR-0393](ADR-0393-one-item-transfer-module.md)), beside a block. A block container comes first; among several carts the oldest is taken, where vanilla takes a random one.
- As in vanilla, a moving cart cannot pass through another cart.
- Cart screens raise no plugin events.

## Consequences

- A new kind adds a variant, and the compiler points to what it must answer.
