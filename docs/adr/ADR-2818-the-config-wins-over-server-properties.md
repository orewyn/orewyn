# ADR-2818. orewyn.toml wins over a server.properties that every start reads

## Context

Admins and hosting panels edit `server.properties`. An instance reads only `orewyn.toml`, so such an edit does nothing after `orewyn import` ([ADR-0336](ADR-0336-import-the-settings-of-a-vanilla-server.md)). A new `orewyn.toml` sets every key ([ADR-0021](ADR-0021-create-a-missing-config-file.md)), which would hide every property.

## Decision

- **Order.** A value comes from `orewyn.toml`, else from `server.properties`, else from the default. This holds for each key, not for each file or table. A key that `orewyn.toml` sets to its default is set. A list is one value.
- **Secrets.** `management.secret` and `management.secret-file` are one value here: with either in `orewyn.toml`, the secret of `server.properties` is not used.
- **Place.** The file is `server.properties` in the working folder, where vanilla has it. No key names another one. Only an instance with `mode = "standalone"` reads it.
- **When.** It is read at each start, by every command that reads `orewyn.toml`. An edit while the instance runs waits for the next start.
- **A new config.** When there is a `server.properties` and no `orewyn.toml`, the file that Orewyn creates sets only `config-version`. Every other key is in it as a comment, with its default. Without a `server.properties`, ADR-0021 holds as it is.
- **One mapping.** The start and `orewyn import` turn properties into keys with the same code. An older `orewyn.toml` is upgraded before the two are joined, and the checks run on the joined config.
- **Worlds.** The start takes no world from `server.properties`: not `level-name`, `level-seed`, `level-type`, `generator-settings`, `generate-structures`, `difficulty` or `hardcore`. The worlds are those of `orewyn.toml`, or the default world. An admin who wants the vanilla worlds asks for them with `orewyn import` or a world table.
- **Listeners.** `server.properties` can turn on RCON, Query and the management protocol, but never sets their address. They listen on localhost until `orewyn.toml` sets `bind`.
- **Writing.** Orewyn never writes `server.properties`. A change over the management protocol or by a command lasts as long as before ([ADR-0317](ADR-0317-change-settings-and-rules-while-running.md), [ADR-0686](ADR-0686-a-set-default-game-mode-is-kept.md)).
- **The log.** The start names the properties that it applied, those that `orewyn.toml` hides, and each one that it does not apply, with the reason. It logs names, never values. An error in a joined value names the property and the file.
- **Who can read it.** The warning of [ADR-0535](ADR-0535-owner-only-config-and-logs.md) covers a `server.properties` whose RCON password or management secret is used.

## Consequences

In a folder that already has a complete `orewyn.toml`, a `server.properties` changes nothing until the admin takes keys out of `orewyn.toml`; the log says so. An instance with a short `orewyn.toml` next to a `server.properties` gets new values at its next start.

The vanilla worlds need the generator of a plugin, and saving into them changes them for vanilla. A start that took them from the file would do that unasked, or would fail without the plugin.
