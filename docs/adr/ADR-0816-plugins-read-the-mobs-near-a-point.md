# ADR-0816. Plugins read the mobs near a point, whoever spawned them

## Context

A plugin that runs beds has to keep a player awake when a monster is near ([#2141](https://github.com/orewyn/orewyn/issues/2141)), but a plugin reads only the mobs that it spawned. Which mobs keep a player awake is vanilla behaviour, which belongs to a plugin ([ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md)).

## Decision

- `host:entities/read.mobs` lists the living mobs of the loaded chunks within a radius of a point, nearest first, each with UUID, type and feet. Players, armour stands and dying mobs are left out. The SDK has `ctx.mobs_near`.
- There is no question about monsters or beds: the plugin filters by type and by the box that it wants.
- As the other reads by point ([ADR-0518](ADR-0518-plugins-name-placed-entities-by-uuid.md)), the kernel publishes them at the end of each tick once a plugin imports the call.

## Consequences

- The kernel copies every living mob of the loaded chunks each tick while a plugin imports `mobs`.
- An answer is as old as the last tick.
- A plugin cannot ask whether a mob is angry, so it cannot leave out a calm zombified piglin.
