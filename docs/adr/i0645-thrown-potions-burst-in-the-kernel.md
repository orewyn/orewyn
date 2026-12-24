# i0645. Thrown potions burst in the kernel, and clouds are kernel state

Status: accepted

## Context

[Issue 645](https://github.com/orewyn/orewyn/issues/645) asks for splash and lingering potions. They fly by the engine of [ADR i0642](i0642-projectiles-fly-in-the-kernel.md). What they do when they burst needs the potion of the item, the effects of [ADR i0199](i0199-status-effects-are-synced-by-difference.md) and an area effect cloud that lasts. Vanilla's data generator does not write the potions out.

## Decision

- The potions are a table in `orewyn::kernel::combat`, copied from vanilla's `Potions`, as the foods are copied from `Foods`.
- The kernel reads `potion_contents` and `potion_duration_scale` when the potion is thrown, and the shot keeps what it does.
- A cloud is an entity with a part that the kernel keeps in `Projectiles`. Tracking shows it, and its radius and colour are its entity data.
- A splash adds effects and damages or heals through the same paths as food and hits. Instant damage is `indirect_magic`, so plugins cancel it as any damage.
- Proof: `cargo xtask projectile-record` throws the potions of `tests/vanilla/projectiles/cases/splashes.json` at a pig in the vanilla server. The same rules give the same effects, durations and damage.

## Consequences

- Mobs take no effects until they have health (issue 207), so a water bottle does not hurt them.
- `ponytail:` clouds are not saved, and dispensers do not throw potions yet ([issue 680](https://github.com/orewyn/orewyn/issues/680)).
