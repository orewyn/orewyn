# ADR-0698. A creative client gets `custom_data` and gives it back

## Context

A creative client writes its own copy of a stack when it moves one, so a component that it is not sent is lost. Vanilla sends every component that it saves, with the save codec where it has no other, so `custom_data` reaches the client. This replaces what [ADR-0220](ADR-0220-component-codec-on-the-packet-types.md) and [ADR-0424](ADR-0424-data-that-plugins-store.md) say about `custom_data` and creative clients.

## Decision

- `minecraft:custom_data` is a component of the schema. It is sent and read back like every other one.
- The components of a stack from a creative client are stored with the entries of every compound in the order of their names, which is the order plugins write. Stacks merge when their component bytes are equal, and a vanilla client keeps compound entries in no order.

## Consequences

- A player in creative mode can change the values of plugins on an item, or make an item with any values, as in vanilla. A plugin must not trust an item value where such a player is not trusted.
- Clients can read the values of items, so a plugin must not keep secrets in them.
- The limits on a creative stack hold for `custom_data` too: the packet budget and the bytes of components that a stack keeps. A stack over that limit, which only data from outside can make, comes back without its components.
- An item whose compounds were written in another order, by a command for one, does not merge with a copy that a creative client made.
