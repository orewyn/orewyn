# ADR-0560. A plugin's mob can have a body that the core runs

## Context

A mob of a plugin has to be hurt, led and saved with what happened to it, and the rules for that are in the kernel.

## Decision

- `host:entities/write.spawn-mob` spawns a mob with a body: its health and, if it has one, the loot table that it drops. `spawn` stays without one, for markers, displays and mobs that a plugin runs wholly itself.
- The body is the core's and the mind the plugin's. A body takes hits, effects, fire and falls, dies and drops, is led, carries one player, wears what a dispenser puts on it, and is saved with its chunk. No vanilla mind acts on it: it gets angry at nobody, calls nobody and does not burn in the sun.
- The plugin hears and changes this through `orewyn:world/entity-damage` and `entity-death` ([ADR-0516](ADR-0516-plugins-hear-the-damage-of-mobs.md)), `orewyn:player/leash-entity`, `interact-entity` and `mount`. There is no event of its own for bodies.
- A player gets on by using the mob with an empty hand without sneaking. A plugin that does not want it cancels the use. The mob stays where its plugin and the physics put it; the rider does not steer it.
- A lead holds a body whatever type it looks like, and a dispenser puts armour and held gear on it whether or not the type picks things up. The type still gives the size, what the undead take, a monster's armour and experience, and the saddle and body slots.
- `spawn-mob` is behind the permission of `spawn`. The type is a living one, the health is finite, above 0 and at most 1024, and the loot name at most 256 bytes. The number of bodies counts as entities of the plugin. A stored body with another health is left out or capped.

## Consequences

Mobs that a `[plugin.spawns]` rule brings have no body, a body hears no `effect-change`, and feeding, taming and shearing are the plugin's.
