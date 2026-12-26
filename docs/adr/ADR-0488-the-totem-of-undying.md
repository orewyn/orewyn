# ADR-0488. The totem of undying

## Context

Vanilla lets a player who would die use up an item with `minecraft:death_protection`, which only the totem of undying has by default. The kernel does not read default item components.

## Decision

The kernel names the totem and its effects. It checks the hands where a blow leaves a player with no health, before anything hears of a death, so `orewyn:player/death` is not raised for a saved player. Damage that bypasses invulnerability, such as the void, still kills, and so does a health of 0 that a plugin sets (vanilla's `generic_kill`).

## Consequences

An item that a command or plugin gives `death_protection` protects nothing, and a totem whose component was changed keeps vanilla's effects.
