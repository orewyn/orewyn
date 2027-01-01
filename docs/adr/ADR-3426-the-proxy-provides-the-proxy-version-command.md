# ADR-3426. The proxy provides the proxy-version command

## Context

A proxy can run another Orewyn version than the game instance that a player is on, and `/version` answers for that instance. [ADR-3413](ADR-3413-the-commands-that-orewyn-provides.md) gives the proxy `/proxy-version`.

## Decision

- The proxy adds `/proxy-version` to the command tree of every instance that its player is on, an external one included, and answers it itself. No instance gets the line. It shows the lines of `/version` ([ADR-3187](ADR-3187-plugins-may-replace-the-version-command.md)) for the proxy.
- It has the permission `orewyn:command.proxy-version` with level 0, which `commands.permissions` of the proxy moves, checked against its `ops.json`. `commands.disabled` of the proxy turns it off.
- As `/instance` ([ADR-3424](ADR-3424-the-proxy-provides-the-instance-command.md)), the proxy's command comes before a plugin's of the same name on an instance.

## Consequences

- A plugin of a game or external instance cannot answer `/proxy-version` while the proxy has it.
- No plugin can allow or deny it to a single player.
