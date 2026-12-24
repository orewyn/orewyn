# i0406. Change settings and game rules while the instance runs

Status: accepted

## Context

A management client reads and changes game rules and server settings ([ADR 0697](0697-the-management-protocol.md)). Vanilla has one set of rules per save and writes changed settings to `server.properties`. An instance can have several saves, and orewyn never writes its config file.

## Decision

- **Rules of the default world.** `gamerules`, `gamerules/update` and `gamerules/updated` are about the default world (`worlds.default`) and the worlds that share its save, as the protocol names no world. A change in a world of another save sends no notification. Experimental rules are not listed.
- **Until the instance stops.** A changed setting lasts until then, as `whitelist on` does. It is not written to the config file.
- **One place.** `orewyn::model::LiveSettings` holds `motd`, `max_players`, `use_allowlist`, `accept_transfers` and `view_distance`. The config fills it. Commands and the protocol change it through the kernel, so a replay sees the change; a replay starts from the config.
- **Game instance.** With `mode = "game"`, the settings of the server list, the view and the connections (`motd`, `accept_transfers`, `view_distance`, and those of [i0778](i0778-connection-and-access-settings.md)) are not served, because the proxy holds the server list and the players' views. `rpc.discover` leaves them out.
- **Limits.** `view_distance` is 2 to 32, `max_players` 0 to 2147483647, and `motd` at most 4096 bytes.

## Consequences

A panel changes these without a restart, but must set the settings again after one. The rules of another save cannot be read or changed over the protocol.
