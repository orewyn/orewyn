# ADR-0317. Settings and game rules change while the instance runs and are not written back

## Context

A management client reads and changes game rules and server settings ([ADR-0253](ADR-0253-the-management-protocol.md)). An instance can have several saves, and orewyn never writes its config file.

## Decision

- **Rules of the default world.** `gamerules`, `gamerules/update` and `gamerules/updated` are about the default world (`worlds.default`) and the worlds that share its save, as the protocol names no world. A change in a world of another save sends no notification. Experimental rules are not listed.
- **Until the instance stops.** A changed setting lasts until then and is not written to the config file.
- **One place.** `orewyn::model::LiveSettings` holds `motd`, `max_players`, `use_allowlist`, `accept_transfers` and `view_distance`. The config fills it. Commands and the protocol change it through the kernel, so a replay sees the change; a replay starts from the config.
- **Game instance.** With `mode = "game"`, the settings of the server list, the view and the connections (`motd`, `accept_transfers`, `view_distance` and those of [ADR-0420](ADR-0420-connection-and-access-settings.md)) are not served, because the proxy holds the server list and the players' views. `rpc.discover` leaves them out.
- **Limits.** `view_distance` is 2 to 32, `max_players` 0 to 2147483647, and `motd` at most 4096 bytes.

## Consequences

A changed setting must be set again after a restart. The rules of another save cannot be read or changed over the protocol.
