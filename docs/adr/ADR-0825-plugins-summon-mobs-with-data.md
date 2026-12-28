# ADR-0825. Plugins summon mobs with their data

## Context

A plugin could make an entity of its own, but not a mob with a name and equipment that is the game's from then on, as `/summon` does (issue #1726).

## Decision

- `host:entities/write` gets `summon`, which takes the NBT as network NBT, empty for none.
- It runs the same code as the `/summon` command, so what the NBT runs is the same for both.
- It makes mobs only. Lightning has `strike`, and the other things that `/summon` could make have calls of their own ([ADR-0692](ADR-0692-what-plugins-make-belongs-to-the-core.md)).

## Consequences

- The mob has no number and no owner, so the plugin does not get a handle to it. It finds it by a tag or a selector.
- NBT that the command keeps and does not run is kept and not run here too.
