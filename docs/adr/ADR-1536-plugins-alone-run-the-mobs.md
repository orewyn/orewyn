# ADR-1536: Plugins alone run the mobs

Status: accepted. Supersedes [ADR-0240](ADR-0240-the-vanilla-mobs-are-a-native-module.md) and [ADR-1771](ADR-1771-the-built-in-mobs-do-not-cross-the-contract.md).

## Context

The minds of the vanilla mobs, their spawn lists, villager trade and beehives are vanilla behaviour, which Fallow owns ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). `fallow:mobs` runs them, so the instance had a second copy.

## Decision

The instance has no mind, no spawn list, no trade of villagers and no bee that moves by itself. The parts `vanilla:mobs`, `vanilla:hives` and `vanilla:trading` are gone. The spawn cycle stays, with the lists of the plugin that runs a world's mobs and the rules of plugins. Phantoms appear only in a world whose mobs a plugin runs. A world that names `mobs = "vanilla:mobs"` stops the start and names `fallow:mobs`.

## Consequences

- Without such a plugin mobs stand still, none appear by themselves, villagers do not trade, and no bee goes into or out of a hive.
- The removed entries in `[plugins]` do nothing and can be deleted.
- Golems are still built from blocks by the instance, until Fallow builds them (orewyn/fallow#557).
