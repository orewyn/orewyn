# ADR-0569. Plugins see what players ride

## Context

An anti-cheat plugin must judge the moves of vehicles, and the client that steers a vehicle says where it is.

## Decision

- A move of a steered vehicle is a client action like a move of a player: `orewyn:player/vehicle-move`, which `cancel` refuses. It has a sequence number and an arrival time, and a replay records it.
- A cancel puts the client's vehicle back with the packet the instance sends for a move it refuses itself. The packet has no confirmation, so the instance drops the driver's moves until one is at that place.
- `orewyn:player/mount` and `orewyn:player/dismount` are player changes that have happened ([ADR-0360](ADR-0360-player-change-events.md)). A player that leaves raises only `orewyn:player/leave`.
- `host:clients/read` `riding` reads what a player sits on, as of the start of the tick.
- Nothing names a kind of vehicle: a `ride` holds the ID of the vehicle's type as data.

## Consequences

A client that does not answer the correction cannot move its vehicle until it gets off.
