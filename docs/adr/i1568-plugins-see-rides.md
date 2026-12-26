# i1568. Plugins see what players ride

Status: accepted

## Context

An anti-cheat plugin must judge the moves of vehicles. The client that steers a vehicle says where it is, and no contract told a plugin of it ([riding and boats](../design/riding.md)).

## Decision

- A move of a steered vehicle is a client action like a move of a player: `orewyn:player/vehicle-move`, which `cancel` refuses. It therefore has a sequence number and an arrival time, and a replay records it. A move that nobody watches is applied as before.
- A cancel puts the client's vehicle back with the packet that the instance already sends for a move it refuses itself. The packet has no confirmation, so the instance drops the driver's moves until one is at that place, which is how vanilla's client answers.
- `orewyn:player/mount` and `orewyn:player/dismount` are player changes that have happened ([ADR i0513](i0513-player-change-events.md)). A player that leaves raises only `orewyn:player/leave`.
- `host:clients/read` `riding` reads what a player sits on, as of the start of the tick.
- Nothing names a kind of vehicle: a `ride` holds the ID of the vehicle's type as data.

## Consequences

- A vehicle that players can ride later raises the same events, if it seats them through `kernel::riding`, names itself there and takes moves through `steer_boat`'s place.
- A client that does not answer the correction cannot move its vehicle until it gets off.
