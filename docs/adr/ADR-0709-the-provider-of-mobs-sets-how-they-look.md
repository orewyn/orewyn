# ADR-0709. The provider of mobs sets how they look

## Context

The provider of `orewyn:mobs/api` chooses what a mob does, but a client shows the mob's variant, pose and state from data that only the instance writes.

## Decision

- The answer of `think` carries `looks`: the keys of the appearance table that change, with their values. They are the keys of an NPC's look, and `pose`.
- A key that is not set keeps what the mob shows. Keys that share one value of the client's data keep each other's bits.
- `baby` and `size` are refused: they change the body, which belongs to the instance.
- A key that the type does not have, or a value that the key does not take, refuses all the looks of that answer and is logged. The rest of the answer applies.
- A pose is checked by its name only. Every type has the value in the client's data, and the client draws what its model knows.
- The looks are the entity data of the mob, so they are sent, saved and loaded as such.

## Consequences

- There is no call that sets the looks outside a tick, and a provider cannot read back what a mob shows.
- A look that the instance also writes, such as the wool of a sheared sheep or the sitting of a tamed wolf, is what was written last.
- Looks are saved as orewyn's entity data, not as vanilla's keys, so vanilla shows a saved mob in its stored look.
