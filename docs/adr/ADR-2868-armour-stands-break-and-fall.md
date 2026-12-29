# ADR-2868. Armour stands break and fall in the kernel, and plugins decide with the events of what hangs

## Context

A placed stand floated where it was put and could not be broken, so a survival player could not get it back. [ADR-0262](ADR-0262-placed-entities-live-in-their-chunk.md) keeps stands as chunk data, which has no velocity and no health.

## Decision

Stands stay chunk data. The kernel drops each by vanilla's gravity, and keeps its speed and the tick of the last hit beside the chunk, unsaved. Hands, shots and explosions break it by vanilla's rules, and a use swaps the piece that the height of the click is on. A player who breaks one raises `orewyn:player/break-hanging`, and a swap or a name tag `orewyn:player/edit-stand`, so that a plugin that protects what hangs protects stands too. A shot or a blast with no online player behind it raises `orewyn:world/break-entity`, as for a frame ([ADR-3136](ADR-3136-plugins-keep-hanging-entities-that-no-player-breaks.md)).

## Consequences

`break-hanging` now names armour stands as well as frames and paintings, and a first hit raises it as the breaking one does. Fire, cactus and `/kill` do not harm a stand, and pistons and flowing water do not push one. A stand that is falling when its chunk unloads starts again from rest. Every stand near a player is tested for a fall each tick.
