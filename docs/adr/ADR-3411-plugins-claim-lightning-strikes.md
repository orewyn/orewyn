# ADR-3411. A plugin claims what a lightning strike does to a block

## Context

The cleaning of struck copper belongs in Fallow ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). The event `orewyn:world/lightning-strike` comes before the bolt, and a cancel takes the whole bolt, so it cannot replace only the cleaning.

## Decision

`[plugin.blocks]` takes the hook `lightning-strike`. It runs in step when the bolt comes down, after a lightning rod takes its power. The handler returns whether it took the strike. If it did, the core cleans no copper. If the plugin fails, the claim holds, as for [projectile hits](ADR-3406-plugins-claim-projectile-hits.md).

## Consequences

Fire, the signal of a rod and its sparks stay with the core.
