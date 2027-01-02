# ADR-4111. A subscription to the tick can sleep while nobody is online

## Context

A plugin with a tick system is called in every tick, and waking it costs processor time even when it finds no player to work for (issue #4111). Timers that it starts on join and cancels on leave would also work, but they run at another place in the tick than the tick system does.

## Decision

`[events."orewyn:instance/tick"] when = "players-online"` in the manifest makes the plugin hear the tick only while a player is online, or in a tick in which the plugin is called for something else, such as an event or a timer. It also holds for a tick system in the code. The ticks that it sleeps through are not counted: its next event stands for one tick.

## Consequences

The plugin still gets its events, messages and due timers while nobody is online, and the tick that finishes what such a call left. It cannot count the ticks that it slept through from `elapsed_ticks`; a plugin that needs them compares `ctx.tick()`.
