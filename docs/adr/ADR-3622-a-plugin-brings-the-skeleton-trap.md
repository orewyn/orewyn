# ADR-3622. A plugin brings the skeleton trap

## Context

Which mob comes where is a plugin's ([core](../design/core.md)), and `fallow:mobs` now leaves and springs the skeleton traps itself. The kernel still ran its own trap beside it ([ADR-0427](ADR-0427-the-kernel-runs-lightning.md), [ADR-0433](ADR-0433-plugins-decide-lightning-strikes.md)).

## Decision

The kernel leaves and springs no skeleton trap. The value `trap` leaves the `lightning-cause` of `orewyn:world/lightning-strike`, and `summon` does not read `SkeletonTrap`.

## Consequences

Without a plugin a storm brings no horse. A plugin that names the cause `Trap` must drop it. Like any data that `summon` does not read, `SkeletonTrap` stays with the mob.
