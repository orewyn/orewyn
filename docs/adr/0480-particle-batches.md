# 0480. Particle effects and particle batches

Status: accepted

## Context

Plugin authors want to build complex particle effects, as libraries such as ParticleSFX give Bukkit plugins. `host:display/write.particle` ([ADR 0118](0118-host-display.md)) shows one kind of particle without options, at one point, for one host call, so a coloured, animated shape was not possible and a large one cost a call for every point.

## Decision

- The effects engine is `orewyn::kit::fx` in `orewyn-kit`: pure and `no_std`. An effect is a value of layers on a timeline, and the particles of a tick are a function of the tick. It holds no closures, so it can be cloned and compared, and tests and replays see the same frames.
- A new function `particles` of `host:display/write` shows a batch to one player: an origin, at most 64 kinds (name, force flag, options) and at most 2048 particles (kind, offset, velocity), as bytes ([the WIT](../../wit/deps/host-display/display.wit)). `orewyn::model::particles` reads it and checks every limit and number before the edge sees it.
- The options are neutral values, not packet types. The edge pairs the name with them. The host checks that a block state exists, and the reader that a dust size is from 0.01 to 4, because the client drops its connection otherwise.
- A velocity is sent as the client's directional form: a count of 0, the velocity as the spread and a speed of 1.
- The edge writes a whole batch at once.
- The function is added to `host:display@0.1.0`, as earlier slices added theirs; plugins built before keep working.

## Consequences

A plugin shows thousands of particles with a few host calls. Each particle is still one packet, so the bytes a player receives grow with the effect; a plugin keeps them down with `every`, `sparse` and `Motion`. `ponytail:` there is no call for all players near a point, so a plugin calls once for each player. Upgrade path: a `particles-near` call that encodes the batch once. `ponytail:` `item` and `vibration` particles are not supported. Upgrade path: more option tags when the SDK has item and position sources.
