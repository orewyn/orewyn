# ADR-0367. Plugins set the settings of a world

## Context

A minigame needs a match world with its own time, weather, rules, difficulty, border and spawn, set before a player sees it.

## Decision

- `host:worlds` has readers in `read` and `set-*` functions in `manage`. A setter is checked at the call, queued with the other changes of the worlds, and applied by the same kernel code as the command. It takes a world that the same tick creates, so `create` has no second set of options: the calls after it apply before the world's first client.
- Readers answer from what the kernel published at the start of the tick.
- Every set, by a plugin, a command, a management client or a night's sleep, raises `orewyn:world/settings-changed` with the world. Its `other-world` field names the setting, so the event record of the plugin ABI does not change. A set that leaves a time, difficulty or rule as it was raises nothing. Time that passes and weather that changes by itself raise nothing.
- A temporary world that unloads loses its settings.

## Consequences

A plugin that needs the new value reads it. Numbers that are not whole cross the contract as text. A world that shares a save shares its rules, difficulty, weather and border; the event names only the world that the set named.
