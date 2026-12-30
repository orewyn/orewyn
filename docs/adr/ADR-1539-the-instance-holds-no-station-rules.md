# ADR-1539. The instance holds no rules of crafting stations and loads no vanilla recipes by itself

## Context

Stations and vanilla's recipes are vanilla survival behaviour ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)), and the plugin `fallow:crafting` passes the recordings that the instance passed.

## Decision

The instance keeps the screens, the slots, the hoppers, the fuel, how an anvil wears, the patterns of a loom, the maps of a cartography table, and the pyramid, beam and frame of a beacon or conduit. It has no rules of an anvil, an enchanting table or a grindstone and no powers of a beacon or conduit: the plugin that claims the block gives them. A furnace, campfire, brewing stand or smithing table that no plugin claims runs the recipes of data packs and plugins. Vanilla's crafting and stonecutting recipes load only when a plugin turns them on ([ADR-0709](ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md)). The switch `vanilla:crafting` is gone, and a config that has the key stops the start.

## Consequences

An instance with no plugin crafts, cooks, brews and enchants nothing of vanilla's. An admin who had `vanilla:crafting` in the config installs `fallow:crafting` and deletes the key.
