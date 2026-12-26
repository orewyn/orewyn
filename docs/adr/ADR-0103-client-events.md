# ADR-0103. Every client action takes one ordered path to plugins

## Context

A plugin must see what each client does, packet by packet, and stop it at the source.

## Decision

- The edge puts every client action on one bounded queue, in packet order, as `orewyn::model::ClientAction`.
- Every client event has the body `client-event {player, seq, action}`. Events of one type reach a plugin in one batch, so `seq` orders a move against a pong.
- An action raises an event only when a plugin subscribes to it. Otherwise the last move of a tick wins.
- With a subscriber, each move packet is its own `orewyn:player/move` event, and the position changes when the event applies. A Cancel teleports the client back to the kernel's position, and its moves do not count until it confirms. Moves of the same tick behind the cancelled one are refused.
- The kernel counts the teleports it orders, and the edge reports the count that the client confirmed, so queued moves cannot undo a [teleport](ADR-0089-host-clients-and-the-setback-rule.md).
- `ctx.ping(player, number)` sends the protocol's ping. The pong raises `orewyn:player/pong` in the same stream as the moves.
- A move event times out open: a slow plugin must not freeze every player.

## Consequences

- A plugin that watches moves costs one event per packet, about twenty a second for each player.
- Any plugin sees every pong, so plugins that ping pick their own range of numbers.
- A teleport whose command is dropped by a full queue holds the player's moves until the next teleport.
