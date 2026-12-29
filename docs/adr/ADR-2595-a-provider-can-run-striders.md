# ADR-2595: The provider of a world's mobs can run striders

Status: accepted
Date: 2026-12-28

## Context

A strider had no body, so the drive of a mind moved nothing, and fallow cannot write the mob ([orewyn#2595](https://github.com/orewyn/orewyn/issues/2595)). What a strider chooses to do is vanilla gameplay and belongs to fallow. How it stands on lava, and what hurts it, is physics that no drive can express.

## Decision

The strider walks as other mobs do ([ADR-0274](ADR-0274-living-entities-on-physics.md)), and its body has a flag, `Mover::strides`. `vanilla:physics` then does what 26.4.1 does: a lava source with no lava above holds it half a block up, lava does not slow it, and in lava it rises. The instance makes it fire immune, hurts it in water and rain and lets lava end its fall. A provider of mobs shows it cold with the look `cold`.

A mind chooses where it goes, when it is cold and how much it slows.

## Consequences

A path does not lead over lava, so a mind drives a strider straight across it. A thrown water bottle does not hurt it yet, and the other fire immune types of vanilla still burn.
