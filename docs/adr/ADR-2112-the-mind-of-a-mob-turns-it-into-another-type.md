# ADR-2112. The mind of a mob turns it into another type

## Context

Vanilla turns mobs into others, such as a zombie that drowns, and a plugin that provides `orewyn:mobs/api` cannot ([#2112](https://github.com/orewyn/orewyn/issues/2112)). The kernel did not ask the mind of a mob that rides something, so such a mob could not turn.

## Decision

`MobAction::becomes` names the new type. The kernel replaces the mob with the code that lightning and shears use, which keeps the name, gear, age, vehicle, riders, lead, tags, plugin values and whether the mob despawns. A plugin's mind is also asked about a mob that rides something, unless the mob has `NoAI`. Of that answer the kernel applies only `looks` and `becomes`.

## Consequences

The new mob has a new ID and UUID, full health and a new mind. A plugin pays for the thinking of its seated mobs. The vanilla minds are still not asked about a mob that rides.
