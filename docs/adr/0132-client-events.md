# 0132. One path for client events

Status: accepted

## Context

A plugin must see what each client does, packet by packet, and stop it at the source ([client events milestone](../milestones/client-events.md)). Movement, pings, swings, digging and menu clicks are all of that kind. Until now the edge sent only a position, and the kernel kept the last one of each tick. Three threads build client events at once, so the path has to be shared.

## Decision

- The edge puts every client action on one bounded queue, in packet order, as `orewyn::model::ClientAction`. A new event adds a variant, an `events.toml` entry, a WIT case and an SDK type; queueing, raising and ordering are shared.
- Every client event has the same body, `client-event {player, seq, action}`. Events of one type reach a plugin in one batch, so `seq` is what orders a move against a pong.
- An action raises an event only when a plugin subscribes to it. Otherwise moves apply as before: the last one of a tick wins.
- With a subscriber, each move packet is its own `orewyn:player/move` event. The position changes when the event applies. A Cancel teleports the client back to the kernel's position, and the player's moves do not count until the client confirms it. Moves of the same tick behind the cancelled one are refused.
- The kernel counts the teleports it orders, and the edge reports the count that the client confirmed. This also stops moves that were already queued from undoing a `host:clients` teleport ([ADR 0111](0111-host-clients-and-the-setback-rule.md)).
- `ctx.ping(player, number)` sends the protocol's ping. The pong raises `orewyn:player/pong` in the same stream as the moves, so a plugin can bracket a change: what arrives before the pong was done before the client saw the change.
- A move event times out open: a slow plugin must not freeze every player.

## Consequences

- A plugin that watches moves costs one event per packet, about twenty a second for each player.
- Replays record every client action, not one position a tick.
- Any plugin sees every pong, so plugins that ping pick their own range of numbers.
- A teleport whose command is dropped by a full queue holds the player's moves until the next teleport.
