# ADR-3642. A plugin asks for a call with the blocks of a world

## Context

`spawn-natural` and `count-entities` work only while the host calls a claimed block ([ADR-2573](ADR-2573-plugins-spawn-natural-mobs-from-block-hooks.md)), because they need the chunks and the entities of the instance to answer at once. A spawner minecart is no block, and its plugin has to run it from a tick.

## Decision

`host:blocks/write.visit` asks for a call of `orewyn:block/behaviour.visits` at a position, at the end of the tick. The call has all that a hook of a claimed block has, so the plugin runs the spawner of a cart with the code that runs a spawner block, and the spawn rules, the light limits and the entity limit hold the same way. The position need not be claimed. The plugin claims at least one block hook that is no station hook, which makes sure that it exports `visits`. `host:entities/write.restart-spawner` tells the clients of a spawner minecart that its delay started again, with the entity event of vanilla.

## Consequences

- A spawn from a tick takes a visit: the plugin asks in one call and spawns in the next, in the same tick.
- A plugin that claims no block cannot visit, and its call does nothing.
- A visit may name any position, so it adds no claim to a manifest and no permission beyond `host:blocks/behaviour`.
- At most 256 visits for each plugin and tick, counted with its other causes.
