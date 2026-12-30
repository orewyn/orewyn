# ADR-3424. The proxy provides the instance command

## Context

`/instance` moves players between the instances of a cluster, which only a proxy can do. Each game instance provided it and asked the proxy ([ADR-0294](ADR-0294-switching-instances.md)), and the proxy also read it from a player on an external instance ([ADR-0298](ADR-0298-switching-to-external-instances.md)).

## Decision

- **Only the proxy provides `/instance`.** It puts the command into the tree of every instance that its player is on, completes it and runs it. No instance gets the line. A standalone instance and a game instance have no such command, and the console of a game instance says that the proxy has it.
- **A plugin may take the name** ([ADR-3414](ADR-3414-a-plugin-takes-any-name.md)). Its command runs where the proxy has none. For a player whom the proxy lets move, the proxy's command comes first.
- **The `ops.json` of the proxy decides.** The command needs level 2 there. The lists of a game or external instance do not count. `commands.disabled` of the proxy turns it off.
- **The proxy has no entities**, so `<targets>` is a player's name or UUID, `@s` or `@p` for the sender, or `@a` for everyone on the sender's instance. A name is that of any player of the proxy. Other selectors and selector options are refused.

## Consequences

- To upgrade a cluster, list the operators who move players in the `ops.json` of the proxy.
- A function, a command block, a sign, RCON or a plugin that runs a command line can no longer move a player with `/instance`. A click on a chat message, a book or a dialog still can, because the client sends the line. A plugin uses `ctx.send_to_instance`.
