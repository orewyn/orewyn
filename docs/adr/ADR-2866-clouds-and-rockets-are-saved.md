# ADR-2866. Clouds and firework rockets are saved with their chunk

## Context

[ADR-0464](ADR-0464-shots-are-saved-with-their-chunk.md) saves arrows and thrown things. The area effect clouds of lingering potions and firework rockets were still lost on a restart or a chunk reload.

## Decision

- A rocket is saved as a shot, with vanilla's `FireworksItem`, `Life`, `LifeTime` and `ShotAtAngle` beside the fields of ADR-0464. Its stars are read from the item.
- A cloud is written with vanilla's `Age`, `WaitTime`, `Duration`, `ReapplicationDelay`, `Radius`, `RadiusPerTick`, `RadiusOnUse`, `Owner`, `potion_contents` and `potion_duration_scale`. Orewyn writes the effects as `custom_effects` with their durations already scaled, and a scale of 1.
- A cloud that another program wrote runs by the same fields.
- A cloud that does not run and was not stored is not saved, so that it cannot stay for ever.

## Consequences

- A rocket that was lit on a glider flies on by itself after a load, as in vanilla.
- Whom a cloud has affected is forgotten, so it can affect them again at once, as in vanilla.
- A cloud with a `custom_particle` is not run, and `DurationOnUse` is not read.
- Fishing bobbers and lightning still do not come back after a load.
