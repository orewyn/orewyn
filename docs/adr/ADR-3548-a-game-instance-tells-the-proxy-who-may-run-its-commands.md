# ADR-3548. A game instance tells the proxy who may run its commands

## Context

The proxy runs `/instance` and `/proxy-version`, but plugins set the permissions of players in the kernel of the game instance that the player is on ([ADR-3528](ADR-3528-plugins-allow-and-deny-permissions-to-players.md)). So no entry reached them ([ADR-3529](ADR-3529-every-command-has-a-permission.md)).

## Decision

- A game instance behind a proxy sends what plugins allow and deny to a player of `orewyn:command.instance` and `orewyn:command.proxy-version` with each command tree, in one message (link version 24). A player who waits for a permission plugin ([ADR-3531](ADR-3531-a-player-waits-for-the-permission-plugin.md)) is denied both.
- What it says goes before the proxy's level and `ops.json`, as on a game instance. `commands.disabled` of the proxy goes before it.
- The proxy keeps it for the connection until a game instance says otherwise, also while the player is on an external instance.
- Until the first command tree of a connection the proxy takes neither command, so a denial cannot be outrun.
- Plugins of the role `proxy` set no permissions. A permission plugin stays where the other commands of a player are.

## Consequences

- Permission plugins work as they are. Each game instance says its own, so an admin who wants the same everywhere runs the same plugin on each.
- A player whom a login plugin sends straight to an external instance has only the proxy's level there.
- A proxy from before link version 24 takes the tree and no entry. A game instance from before it sends none.
- A permission plugin that fails also keeps new players from `/instance`.
