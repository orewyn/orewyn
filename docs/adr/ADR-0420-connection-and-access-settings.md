# ADR-0420. The connection and access settings are vanilla's

## Context

Vanilla has `enforce-whitelist`, `enable-status`, `hide-online-players`, `player-idle-timeout` and `op-permission-level`, and the management protocol changes each.

## Decision

- Keys and defaults are vanilla's, and they are live settings ([ADR-0317](ADR-0317-change-settings-and-rules-while-running.md)).
- Enforced whitelist: removing an entry from the whitelist or the operators, reloading the whitelist, and turning on the whitelist or the enforcement set one flag. The kernel takes it in the next tick and kicks every player who is not on the whitelist, operators included, as vanilla does. A join is checked too.
- The edge times idle players in wall-clock time, from the packets that vanilla counts as actions.
- The server list names up to 12 players by default, as vanilla does, before plugins decide. A plugin that adds to `sample` adds to these names; one that wants only its own lines removes them.

## Consequences

- The server list shows player names unless `hide-online-players = true`.
- A proxy holds the server list and times its players, so a game instance behind it does not serve `status_replies`, `hide_online_players` or `player_idle_timeout`.
