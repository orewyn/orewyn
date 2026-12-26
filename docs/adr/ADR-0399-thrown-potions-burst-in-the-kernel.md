# ADR-0399. Thrown potions burst in the kernel, and clouds are kernel state

## Context

Splash and lingering potions need the potion of the item, status effects ([ADR-0269](ADR-0269-status-effects-are-synced-by-difference.md)) and a cloud that lasts. Vanilla's data generator does not write the potions out.

## Decision

- The potions are a table in `orewyn::kernel::combat`, copied from vanilla's `Potions`.
- The kernel reads `potion_contents` and `potion_duration_scale` when the potion is thrown, and the shot keeps what it does. It flies by `Flight` ([ADR-0398](ADR-0398-projectiles-fly-in-the-kernel.md)).
- A cloud is an entity with a part that the kernel keeps in `Projectiles`. Tracking shows it, and its radius and colour are its entity data.
- A splash adds effects and damages or heals through the same paths as food and hits. Instant damage is `indirect_magic`, so plugins cancel it as any damage.

## Consequences

- Clouds are not saved.
