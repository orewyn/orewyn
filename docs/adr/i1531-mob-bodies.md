# i1531. A plugin's mob can have a body that the core runs

Status: accepted

## Context

Only vanilla mobs had health, so a mob of a plugin could not be hurt, led or saved with what happened to it. The rules for all of that are in the kernel.

## Decision

- `host:entities/write.spawn-mob` spawns a mob with a body: its health and, if it has one, the loot table that it drops. `spawn` stays without one, so markers, displays and mobs that a plugin runs wholly itself do not change.
- The body is the core's and the mind the plugin's. A body takes hits, effects, fire and falls, dies and drops, is led, carries one player, wears what a dispenser puts on it, and is saved with its chunk. No vanilla mind acts on it: it gets angry at nobody, calls nobody and does not burn in the sun.
- The plugin hears and changes this through the events that exist: `orewyn:world/entity-damage` and `entity-death` ([ADR i1365](i1365-plugins-hear-the-damage-and-death-of-mobs.md)), `orewyn:player/leash-entity`, `interact-entity` and `mount`. There is no new event.
- A player gets on by using the mob with an empty hand without sneaking. A plugin that does not want it cancels the use. The mob stays where its plugin and the physics put it; the rider does not steer it.
- A lead holds a body whatever type it looks like, and a dispenser puts armour and held gear on it whether or not the type picks things up. The type still gives the size, what the undead take, a monster's armour and experience, and the saddle and body slots.

## Consequences

The security questions ([standards](../design/security.md)): the new input is a host import behind the permission of `spawn`. The type is a living one, the health is finite, above 0 and at most 1024, and the loot name at most 256 bytes; the number of bodies is the number of entities of a plugin. A stored body with another health is left out or capped. There is no new listener, queue or config key.

Not yet: mobs that a `[plugin.spawns]` rule brings have no body, nobody steers a mount, a body hears no `effect-change`, and feeding, taming and shearing stay the plugin's.
