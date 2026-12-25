# i0520. Plugins set the settings of a world

Status: accepted

## Context

A minigame needs a match world with its own time, weather, rules, difficulty, border and spawn. The kernel holds all of them, and commands set them. `host:worlds` only read the time and the spawn point. A plugin that creates a temporary world must give it its settings before a player sees it.

## Decision

`host:worlds@0.5.0` adds readers to `read` and `set-*` functions to `manage`. A setter is checked at the call, queued with the other changes of the worlds, and applied by the same kernel code as the command. It takes a world that the same tick creates, so there is no second set of options on `create`: the calls after it apply before the world's first client.

Readers answer from what the kernel published at the start of the tick.

Every set, by a plugin, a command, a management client or a night's sleep, raises `orewyn:world/settings-changed` with the world. Its `other-world` field names the setting, so the event record of the plugin ABI does not change. A set that leaves a time, difficulty or rule as it was raises nothing. Time that passes and weather that changes by itself raise nothing.

A temporary world that unloads loses its settings, so a new world with its ID starts afresh.

## Consequences

One event covers every setting, and a plugin that needs the new value reads it. Numbers that are not whole cross the contract as text, as positions already do. A world that shares a save shares its rules, difficulty, weather and border; the event names only the world that the set named.
