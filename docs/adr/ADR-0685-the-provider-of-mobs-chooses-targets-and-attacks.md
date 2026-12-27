# ADR-0685. The provider of a world's mobs chooses targets, hits and shoots

## Context

A plugin that runs the mobs of a world ([ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)) could only bite the player that the core had picked. The core is to decide less, so the copy of the vanilla mobs can leave it.

## Decision

- In a world whose mobs are a plugin's, the core picks no target: its hunting and the anger of a hurt mob are off. A mob goes for whom its `MobAction` names, a player or a mob, until the plugin says otherwise or they can no longer be attacked.
- The plugin learns who hit a mob, and the living mobs of other types near it: at most 8, within 16 blocks or the type's longer `follow_range`.
- An attack is a `MobAttack`: the type's bite, a hit with the plugin's damage and effects, or a shot of an arrow, snowball or small fireball at a point, at the plugin's speed and spread.
- The core keeps damage, difficulty, armour, knockback and the flight of projectiles. The mob is the attacker and the owner of the shot, so it gets the kill.
- The mind decides reach and timing. The core only bounds the numbers.

## Consequences

- A provider that named a `bite` or a `monster` and relied on the core for the target must now choose it.
- The byte forms of `orewyn:mobs/api` change, so a provider must be built again.
- A mob of another type is told of up to 8 mobs, so a plugin does not see a whole crowd.
