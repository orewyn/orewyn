# ADR-3732. Advancements find riding by looking each tick

## Context

A player gets a seat, and someone gets one beside them, by a click, a plugin, a mob that boards by itself or a mob that rides another. Vanilla raises `started_riding` for all of them, and `ride_entity_in_lava` each tick of a ride through lava.

## Decision

The kernel compares each player's vehicle and its passengers with those of the tick before. A new vehicle or a new passenger is `started_riding`. The first look after a join tells nothing. `ride_entity_in_lava` starts where the foot of the vehicle first was below the surface of a lava source. A condition on `passenger` holds when any one who sits on the vehicle is as asked.

## Consequences

A new way onto a seat needs no call for advancements. One who gets on and off within a tick is not told, and one whose vehicle turns into another mob is told again. Flowing lava counts as high as a source.
