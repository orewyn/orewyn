# 0127. Interaction and payload events

Status: accepted. The acknowledgement changed in [0161](0195-block-changes-apply-in-the-kernel.md).

## Context

A plugin must see each thing a client does with its hands and channels (client events milestone, track B): swing, dig, use an item on a block, use an item, select a hotbar slot and send a custom payload. No client can break or place a block yet (breaking and placing milestone), and plugins write no blocks before the temporary worlds milestone. [ADR 0132](0132-client-events.md) gives one ordered path for every client event.

## Decision

- Six events, each a case of `orewyn::model::ClientAction`: `orewyn:player/swing`, `dig`, `use-on-block`, `use-item`, `held-slot` and `payload`. They share the queue, the sequence number and the rule that an event without a subscriber is not raised.
- `dig` and `use-on-block` have a veto field, `cancel`, that fails open. A cancelled event reaches no react handler. The other four have no field.
- The edge answers every dig stage, use and use-on-block packet with `block_changed_ack` at once, cancelled or not. The client then drops the block change that it predicted, so it sees the unchanged world.
- `dig` reports start, abort and finish. Dropping and swapping items use the same packet and raise nothing. The 26.4 swing packet (`punch`) names no hand, so `swing` has none.
- `payload` carries every play-state channel with its bytes, at most 32767, `minecraft:register` and `minecraft:brand` included. `host:clients/read` keeps the values from configuration.
- A held slot outside 0 to 8 is dropped at the edge.
- The values are what the client claims. The host checks no reach, no face and no timing: that is a plugin's work.

## Consequences

A plugin can check and refuse a dig or a placement before the blocks exist. When clients can change blocks (breaking and placing milestone), the apply step of these two events changes the block and the ack follows the apply, not the packet. A client that floods payloads fills the shared action queue, which then drops actions of other clients too; a per-client limit would fix that.
