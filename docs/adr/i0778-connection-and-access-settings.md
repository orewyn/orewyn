# i0778. The connection and access settings of vanilla

Status: accepted

## Context

Vanilla has `enforce-whitelist`, `enable-status`, `hide-online-players`, `player-idle-timeout` and `op-permission-level`, and the management protocol changes each of them. Their behaviour was read from the classes of vanilla 26.4.1.

## Decision

- **Keys and defaults of vanilla**, and the live settings of [i0406](i0406-change-settings-and-rules-while-running.md).
- **Enforced whitelist.** Removing an entry from the whitelist or the operators, reloading the whitelist, and turning on the whitelist or the enforcement set one flag in the live settings. The kernel takes the flag in the next tick and kicks every player who is not on the whitelist, so commands, the protocol and a replay take one path. As vanilla, this includes operators who are not listed. A join is checked too, for a player removed while joining.
- **Idle players are timed by the edge**, in wall-clock time, from the packets that vanilla counts as actions. The edge sees every packet, and the leave that follows is an input that a replay has.
- **The server list sample.** `hide-online-players` needs names to hide, so the server list now names up to 12 players by default, as vanilla does, before plugins decide.

## Consequences

The server list shows player names where it showed none. An admin who wants the old answer sets `hide-online-players = true`. A plugin that adds to `sample` adds to these names; one that wants only its own lines removes them.
- **A proxy** holds the server list and times its players, so a game instance does not serve `status_replies`, `hide_online_players` or `player_idle_timeout`.
