# i0208. Plugin mobs are steered through one batched call

Status: accepted. Reading mobs one call each is replaced by [ADR i1530](i1530-one-plugin-runs-every-mob.md).

## Context

The [mob AI milestone](../milestones/mob-ai.md) asks for `orewyn::mobs` and an example mob ([issue 208](https://github.com/orewyn/orewyn/issues/208)). A plugin already had goals and brains ([ADR i0205](i0205-goals-and-brains-run-in-the-mob-s-own-code.md)), paths and sensors, but no way to move a mob on physics ([ADR i0206](i0206-living-entities-on-physics.md)): it could only teleport it. The SDK gives capabilities, and cooper turns them into features.

## Decision

- `host:entities/write.drive` takes the yaw and the inputs of up to 1,024 mobs in one call, under the permission that spawns them. A call with a number out of range is refused whole; a mob that is gone or does not walk is passed over.
- `side`, `ahead` and `speed` are at most 4, so a plugin cannot make one tick sweep an unbounded box.
- Following a path is `orewyn_shared::ai::Walk`, plain code that a native mob and a plugin mob both compile. It is in orewyn, not in cooper, because it is the other half of the path service: a path is no use to a mob without it.
- `orewyn::mobs` adds nothing else: it names the engine, `Walk` and the drive. Behaviours that are features, such as taming or herding, are not in it.

## Consequences

- A mob thinks a tick or more behind: it reads its place as the last tick left it, and gets senses and paths later.
- The plugin reads its mobs one call each. A batched read is the upgrade when a benchmark asks for it.
- A plugin's mob is outside the spawn cycle: it has no spawn rules or caps of the platform.
