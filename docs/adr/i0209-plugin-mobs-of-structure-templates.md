# i0209. A structure template spawns the plugin mob that looks like its mob

Status: accepted

## Context

Vanilla's templates hold mobs: villagers and animals in villages, a villager and a zombie villager in the basement of an igloo, piglins in bastions. [Issue 209](https://github.com/orewyn/orewyn/issues/209) asks that a mob that a structure holds spawns when its plugin is on. A plugin mob is known by the vanilla type that it looks like ([ADR i0728](i0728-plugin-mobs-join-the-spawn-cycle.md)).

## Decision

- Generation reads the living entities of a template, turns them with the template, and writes their type, place and heading into the entity list of the chunk, where vanilla keeps them. Armour stands are left out.
- When the chunk is new and full, the spawning of the world reads that list. A mob whose type has a `[plugin.spawns.<type>]` rule of a plugin that is on becomes an entity of that plugin. Of two rules for one type, that of the plugin whose ID sorts first counts.
- The rule's category, biomes, light, weight and group are not read. As in vanilla, a structure's mob is persistent: it neither despawns nor counts towards a cap, and the game rule `spawn_mobs` does not stop it.
- There is no new manifest key.

## Consequences

- A type that the spawn cycle does not know, such as a villager, can be held by a structure.
- A saved world keeps the vanilla mob, so vanilla shows it. The rest of its data, such as trades, is not written, because the converted templates hold entity data without tag types.
- A plugin cannot take a structure's mob without also declaring a spawn rule. A rule that names `minecraft:the_void` never spawns by itself.
- Plugin mobs are not saved with their chunk, so after a restart the plugin's mob is gone.
