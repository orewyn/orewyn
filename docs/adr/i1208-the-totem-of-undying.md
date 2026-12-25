# i1208. The totem of undying

Status: accepted

## Context

Vanilla lets a player who would die use up an item with the `minecraft:death_protection` component. The kernel does not read the default components of items: what food and drink do is a table in the code. Only the totem of undying has the component by default.

## Decision

The kernel names the totem and its effects. It checks the hands where a blow leaves a player with no health, before anything hears of a death, so a plugin that watches `orewyn:player/death` hears nothing of a player that a totem saved. Damage that bypasses invulnerability, such as the void, still kills, and so does a health of 0 that a plugin sets, which is vanilla's `generic_kill` damage.

## Consequences

An item that a command or a plugin gives `death_protection` protects nothing, and a totem whose component was changed keeps vanilla's effects. Reading the component of the held stack lifts both.
