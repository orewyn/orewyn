# ADR-0298. Switching to and from external instances

## Context

A player moves between game instances and external instances on one connection, and no orewyn code runs on an external instance.

## Decision

- **One path for every move.** The new instance is asked first: a game instance by its login event, an external one by a whole login that waits before `login_acknowledged`. Only after an accept does the client go to configuration.
- **A game instance asks** with `/instance` or a plugin's move, which may name an external instance.
- **On an external instance the proxy takes `/instance <name>`** from an operator of the proxy (level 2). The command of anyone else is carried to the instance. The command is unknown to the instance's command tree, so the client sends it unsigned. There are no operators of the proxy until the admin names one.
- **The proxy reads only a few packets of a carried player:** those that move the client between play and configuration; `chat_command`; the client's settings, brand and plugin channels; and the answers to its own cookie requests. A packet that cannot be read is carried to the instance.
- **The proxy tells an external instance the client's settings** at a move. A vanilla client sends them only when it first joins, and without them the instance assumes a view distance of 2 and no skin layers.
- One move waits at a time. The login on the external instance and the wait for cookies end after the handshake timeout.
- The log names the instance and why it did not take a player.

## Consequences

- Without forwarding, a vanilla instance knows the player by their offline UUID, while the client keeps the UUID of its first login.
- Boss bars, titles and the tab list header of an external instance are left to the client's own reset at reconfiguration.
