# ADR-0710. A component without a packet codec is sent as it is saved

## Context

A creative client writes its own copy of a stack when it moves one, so a component that it is not sent is lost ([ADR-0701](ADR-0701-a-creative-client-gets-and-gives-back-custom-data.md)). Vanilla 26.4.1 saves `intangible_projectile`, `dispense_behavior`, `map_decorations`, `debug_stick_state`, `recipes`, `lock` and `container_loot` and gives them no packet codec of their own, so it sends each as the NBT of its save codec.

## Decision

- Each of them is a component of the schema with an `nbt` value: the same NBT that the instance stores.
- A value is sent and stored only if it has the shape that vanilla's codec reads (`edge/components/kinds/saved.rs`). Other players are shown the components of a held item, and a client disconnects on one it cannot read.
- The check is of the shape, not all of vanilla's codec. The value of a component predicate, the fields of a dispense behaviour beside `type`, the property name of a debug stick state and the name of an item tag pass as they are.

## Consequences

- Every component that vanilla saves reaches the client and comes back.
- A creative player can put a lock or a loot table on an item, as in vanilla.
- A value of another shape, which only a modified client or data from outside can make, is dropped. A modified client can still make a value that passes and that a vanilla client cannot read.
- A new field or codec in a game version needs its check changed with it.
