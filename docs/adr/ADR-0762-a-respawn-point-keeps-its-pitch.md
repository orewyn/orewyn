# ADR-0762. A respawn point keeps its pitch

## Context

A respawn point held a yaw only, so a plugin could not set which way up or down a player looks on respawn, which vanilla's `/spawnpoint` does.

## Decision

- A respawn point holds a yaw and a pitch. `host:players` carries both, the SDK takes and gives them as a `Rotation`, and the player data keeps them in vanilla's `respawn` compound.
- A point that the kernel sets for a bed or a respawn anchor has a pitch of 0, as the player was turned before. Only a plugin sets another pitch.

## Consequences

`set_respawn_point` and `RespawnPoint` of the SDK change, so a plugin that uses them changes its code. Any finite pitch is kept as it is given, as a yaw is; the plugin clamps it if it wants vanilla's range.
