# ADR-2889. A mind senses its mob's velocity and plays level events

## Context

A plugin's bat could only be steered by its drive, so it reached about two thirds of vanilla's speed. Vanilla's bat changes its own velocity each tick, which needs the velocity of the last tick, and it is heard taking off.

## Decision

The senses of a mob hold its velocity. A mind sets it with the existing `Jet::Push`, for any type. `MobAction::level_event` plays a vanilla level event at the block of the mob, with no data.

## Consequences

- A mind that sets the velocity keeps a knockback only if it starts from the sensed velocity.
- A mind can play any level event without `host:blocks/write`. It changes no block, and each mob plays at most one a tick.
- The batch of `orewyn:mobs/api` and its answers hold one more field each, so a mob provider is built again with the new SDK.
