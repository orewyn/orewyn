# ADR-0277. A plugin's spawn rule claims the structure mob that looks like its mob

## Context

Vanilla's structure templates hold mobs, such as the villagers of a village, and a plugin mob is known by the vanilla type that it looks like.

## Decision

- A mob of a newly generated structure whose type a `[plugin.spawns.<type>]` rule of a plugin that is on looks like becomes that plugin's mob ([ADR-0548](ADR-0548-template-mobs-are-entities-of-the-new-chunk.md)). Of the rules of two plugins for one type, that of the plugin whose ID sorts first counts.
- The rule's category, biomes, light, weight and group are not read. As in vanilla, a structure's mob is persistent: it neither despawns nor counts towards a cap, and the game rule `spawn_mobs` does not stop it.
- There is no manifest key of its own for this.

## Consequences

A plugin cannot take a structure's mob without declaring a spawn rule.
