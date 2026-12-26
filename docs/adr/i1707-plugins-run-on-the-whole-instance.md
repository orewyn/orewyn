# i1707. Plugins run on the whole instance

Status: accepted

## Context

[ADR i1582](i1582-each-plugin-runs-once.md) made each plugin run once, but kept `worlds = [...]` to limit the worlds that a plugin sees. An extension without the list ran in the default world only ([ADR 0036](0036-default-world-selection-for-extensions.md)). The host had to filter events, rows, calls, commands and block claims by world, and an admin had to list new worlds for each extension.

## Decision

A plugin is on for the whole instance or off. Every plugin, extension or foundation, gets the events, rows and calls of all worlds, temporary ones included, and its block claims hold in all of them. Events and rows still say which world they are from.

The key `worlds` in a plugin's config table is refused with "the plugin now runs once, so delete this key". `ContractError::UnavailableInWorld` is gone.

A plugin meant for some worlds decides that in its own code, with a setting of its own if the admin should choose. The settings of a world that name its generator, physics, light or storage belong to the world and stay.

This replaces [ADR 0036](0036-default-world-selection-for-extensions.md) and the sentence "`worlds = [...]` stays" of [ADR i1582](i1582-each-plugin-runs-once.md).

## Consequences

The host has no world filter, and a new world needs no config change. A config that has the key must delete it. A plugin that should act in some worlds only has to check the world, and one that an admin limited before now acts everywhere until it does.
