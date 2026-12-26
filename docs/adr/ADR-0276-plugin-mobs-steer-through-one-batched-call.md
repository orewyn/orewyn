# ADR-0276. Plugin mobs are steered through one batched call

## Context

A plugin that runs a mob needs to move it on physics, not only to teleport it.

## Decision

- `host:entities/write.drive` takes the yaw and the inputs of many mobs in one call, under the permission that spawns them. A call with a number out of range is refused whole; a mob that is gone or does not walk is passed over.
- `side`, `ahead` and `speed` are at most 4, so a plugin cannot make one tick sweep an unbounded box.
- Following a path is `orewyn_shared::ai::Walk`, plain code that a native mob and a plugin mob both compile. It is in orewyn, because a path is no use to a mob without it.
- `orewyn::mobs` names the engine, `Walk` and the drive. Behaviours that are features, such as taming or herding, are not in it.

## Consequences

A mob thinks a tick or more behind: it reads its place as the last tick left it, and gets senses and paths later.
