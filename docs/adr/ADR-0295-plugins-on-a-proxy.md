# ADR-0295. Plugins on a proxy

## Context

A proxy has to check a login before a game instance sees it, and to choose the instance.

## Decision

- **The role decides where a plugin loads.** A proxy loads the plugins that list `proxy`, a game or standalone instance those that list `game`, a service instance those that list `service`. The role comes from `mode`; a reload keeps the role of the start.
- **A proxy runs the same plugin host and tick loop** as a game instance, with no chunk worlds and no player in play: one host, one manifest, one set of limits and permissions.
- **A proxy raises `orewyn:player/login`, and no other host event.** Its plugins run first, then those of the chosen game instance, which may still refuse. The proxy does not raise it again when a player switches.
- **The login event has a field `instance`.** A plugin sets it to a name in `cluster.games` or `cluster.external`. With none, the player goes to the first linked game instance by name. A name that is not linked refuses the login: sending the player elsewhere could put them where the plugin meant to keep them out of. A game instance ignores the field.
- **A host event names the roles that raise it** in its sidecar file (`roles`, per file or per event). A plugin that subscribes to an event that none of its roles raises is refused at the manifest. Events that plugins define are for both roles.
- The player limit is the game instance's. On a proxy, `online` counts its connections and `max` is the largest number.

## Consequences

- A proxy compiles and runs plugins, so it needs their folder, approvals and memory.
- A plugin that fails or times out on a proxy refuses logins.
- A proxy asks a client for the cookies that its own plugins list, then for those of the game instance.
- Plugins cannot answer the server list on a proxy.
