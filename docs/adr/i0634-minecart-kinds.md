# i0634. Minecart kinds are typed, and carts with slots are places of the transfer module

Status: accepted

## Context

Chest, hopper and furnace minecarts add state to the carts of
[ADR i0633](i0633-minecarts.md). Hoppers move items into and out of them
([ADR i0612](i0612-one-item-transfer-module.md)), and players open them.

## Decision

- A cart states its kind as `CartKind`, with the state of that kind in its variant. There are no
  entity components and no untyped data for it.
- A cart with slots is a place of `kernel::inventory::transfer`, beside a block. A block container
  comes first; among several carts, the oldest one is taken, where vanilla takes a random one.
- As in vanilla, a moving cart cannot pass through another cart.
- Cart screens raise no plugin events, as carts raise none.
- The TNT minecart is [issue 722](https://github.com/orewyn/orewyn/issues/722): it needs
  explosions.

## Consequences

One set of transfer rules serves blocks and carts. A new kind adds a variant, and the compiler
points to what it must answer. Plugins still do not see carts or what they hold.
