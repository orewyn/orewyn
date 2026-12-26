# ADR-0154. A size budget for item data and NBT from clients

## Context

A serverbound packet may be 8 MiB after decompression, and one byte of NBT can become dozens of bytes of memory. Vanilla limits one NBT value from the network to 2 MiB.

## Decision

- The protocol counts the memory of each NBT value that it decodes from network form with vanilla's costs, and refuses it over 2 MiB. Stored NBT has its own budget ([ADR-0527](ADR-0527-stored-nbt-has-a-memory-budget.md)).
- The edge refuses a play packet that carries item data or NBT (`set_creative_mode_slot`, `container_click`, `custom_click_action`) with a body over 2 MiB, before it decodes it, and ends the connection.

## Consequences

A packet with many components can spend the budget once for each, but the packet cap bounds their number. A clientbound NBT value over 2 MiB is refused by the test client too.
