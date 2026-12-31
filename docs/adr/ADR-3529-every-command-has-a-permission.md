# ADR-3529. Every command has a permission

## Context

[ADR-3528](ADR-3528-plugins-allow-and-deny-permissions-to-players.md) lets plugins allow and deny named permissions to single players. A built-in command, and a plugin command of level 0, had no name, so no entry reached it.

## Decision

- A built-in command has `orewyn:command.<name>`, with vanilla's level as its default. Its other names share it.
- A plugin command without a declared permission has `vendor:command.<words>`, also at level 0. An alias takes the words of the command that it stands for.
- A form for everyone and a form for operators may share a name. Each keeps its own default, so the first stays open. A level that `commands.permissions` gives the name applies to both.
- `commands.permissions` sets the level of every permission, and a name that nothing has gives a warning at start.
- A proxy reads `orewyn:command.instance` from its own config and checks it against its `ops.json`.

## Consequences

- `*` and `orewyn:*` now deny the built-in commands too, `help` and `msg` among them.
- A level that an admin raises over that of signs or functions stops them from running the command.
- A proxy takes no entry of a plugin for `/instance`, because no kernel of the proxy holds players in play.
