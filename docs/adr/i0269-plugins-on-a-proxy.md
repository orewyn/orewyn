# i0269. Plugins on a proxy

Status: accepted

## Context

A manifest names the [roles](../design/plugins.md) of a plugin, but only game instances ran plugins: a proxy had no plugin host, so it could neither check a login before a game instance saw it nor choose the instance.

## Decision

- **The role decides where a plugin loads.** A proxy loads the plugins that list `proxy`, a game or standalone instance those that list `game`. The role comes from `mode`; a reload keeps the role of the start.
- **A proxy runs the same plugin host and tick loop** as a game instance, with no chunk worlds and no player in play. One host, one manifest, one set of limits and permissions; a second runtime for proxy plugins would have to be kept equal to the first.
- **A proxy raises `orewyn:player/login`, and no other host event.** Its plugins run first, then those of the chosen game instance, which may still refuse. The proxy does not raise it again when a player [switches](i0268-switching-instances.md).
- **The login event has a field `instance`.** A plugin sets it to a name in `cluster.games`. With none, the player goes to the first linked game instance by name. A name that is not linked refuses the login: sending the player elsewhere could put them where the plugin meant to keep them out of. A game instance ignores the field.
- **A host event names the roles that raise it** in its sidecar file (`roles`, per file or per event). A plugin whose roles raise none of an event that it subscribes to is refused at the manifest, not left silent. Events that plugins define are for both roles.
- The player limit stays the game instance's. On a proxy, `online` counts its connections and `max` is the largest number.

## Consequences

- A proxy compiles and runs plugins, so it needs their folder, approvals and memory.
- A plugin that fails or times out on a proxy refuses logins, as on any instance.
- A proxy asks a client for the cookies that its own plugins list, then for those of the game instance.
- A game instance's plugins move a player who is in play ([ADR i0719](i0719-plugins-move-players.md)). Plugins cannot yet answer the server list on a proxy.
