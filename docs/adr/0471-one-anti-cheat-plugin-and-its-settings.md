# 0471. The one anti-cheat plugin: its ID, settings, components and scope

Status: accepted

## Context

[ADR 0470](0470-a-self-learning-anti-cheat.md) puts the whole anti-cheat in one plugin and leaves its ID to the owner. Moving the three packages of [ADR 0151](0151-the-anticheat-as-sdk-plugins.md) into one needs names for the plugin, its switches and its data, and one scope.

## Decision

- The package is `orewyn-anticheat` in `plugins/anticheat/`, and the plugin ID is `anticheat:core`, the proposal of ADR 0470. Changing it later touches the manifest, the handlers' attributes and the component names.
- Each feature is a module (`gate`, `client`, `movement`) and a boolean setting of the same name, true when not set. The plugin reads the three once, because every move asks.
- The settings of the three packages keep their names and share one file, `plugins/anticheat.core/config.toml` ([ADR 0580](0580-a-folder-for-each-plugin.md)), whose commented defaults the manifest ships.
- The components are `anticheat:core/checked` and `anticheat:core/movement`.
- The plugin declares no scope beyond the instance, because the gate counts the logins of all worlds, and no native scope split is possible inside one plugin.
- The manifest has the union of the permissions of the three packages and the roles game and proxy.

## Consequences

- An instance that configured the three old IDs renames its tables, moves their settings into one file and approves the union of the permissions.
- State that the old components held starts again. Nothing of it outlives a session that matters: a player is checked once more, and flag counts start at zero.
- The movement checks no longer run one copy for each world.
