# ADR-4111. A subscription to the tick can sleep while nobody is online

## Context

A plugin with a tick system is called in every tick, and waking it costs processor time even when it finds no player to work for (issue #4111). Timers that it starts on join and cancels on leave would also work, but they run at another place in the tick than the tick system does.

## Decision

`[events."orewyn:instance/tick"] when = "players-online"` in the manifest makes the plugin hear the tick only while a player is online, and in the tick after the last one left. It also holds for a tick system in the code. The ticks that it sleeps through are not counted: its next event stands for one tick.

## Consequences

The plugin still gets its events, messages and due timers while nobody is online. Work that an event of an empty instance leaves for the tick waits until a player joins, so such work needs a timer. A player who joins and leaves between two ticks wakes nothing.
