# Worlds

Preview: this API changes before 0.7.3.

A plugin runs once on an instance. That one copy gets the events, rows and calls of every world where the admin enables the plugin, with `worlds = [...]` in the plugin's config table ([plugins guide](../plugins.md)). No `worlds` list means all worlds for a foundation and the default world for an extension.

## Keep state for each world

State in the plugin's memory serves all worlds. When it belongs to one world, keep it by that world: a map with the world as the key, or a [component](data.md) on the player or entity, which the host keeps. A plugin that holds one counter for "the game" shares it with every world where it runs.

A plugin that runs in the copies of a template (`worlds = ["acme:match-*"]`) keeps the state of each match the same way. Remove the state of a world on `orewyn:world/unloaded`, and reset it on `orewyn:world/reset`: a reset restores blocks, not plugin memory.

## Calls and limits

A contract call that names a world where the provider is not enabled returns "unavailable in this world".

The memory limit and the call deadline of a plugin are for all its worlds together ([limits](limits.md)). Do the work of one call for the worlds that changed, not for every world.

## Timers

A [timer](events.md#timers) belongs to the plugin, not to a world. Put the world, player or entity that it is about into its name.
