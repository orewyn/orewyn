# ADR-0595. Plugins run on the whole instance

## Context

Limiting a plugin to some worlds makes the host filter events, rows, calls, commands and block claims by world, and makes an admin list each new world.

## Decision

A plugin is on for the whole instance or off. It gets the events, rows and calls of all worlds, temporary ones included, and its block claims hold in all of them. Events and rows say which world they are from.

The key `worlds` in a plugin's config table is refused with "the plugin now runs once, so delete this key".

A plugin meant for some worlds decides that in its own code, with a setting of its own if the admin should choose. The settings of a world that name its generator, physics, light or storage belong to the world.
