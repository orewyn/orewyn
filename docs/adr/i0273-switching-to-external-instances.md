# i0273. Switching to and from external instances

Status: accepted

## Context

A proxy moves players between game instances through the configuration state ([ADR i0268](i0268-switching-instances.md)) and carries players on external instances without reading their packets ([ADR i0271](i0271-external-instances.md)). The two have to meet: a player moves between them on one connection ([external instances milestone](../milestones/external-instances.md)). No orewyn code runs on an external instance.

## Decision

- **One path for every move.** The new instance is asked first: a game instance by its login event, an external one by a whole login that waits before `login_acknowledged`. Only after an accept does the client go to configuration.
- **A game instance asks as before.** `/instance` and a plugin's move may name an external instance.
- **On an external instance the proxy takes `/instance <name>`** from an operator of the proxy (level 2, as on a game instance). The command of anyone else is carried to the instance. The command is unknown to the instance's command tree, so the client sends it unsigned.
- **The proxy reads a few packets of a carried player:** those that move the client between play and configuration, so that it knows when it may move them; `chat_command`; the client's settings, brand and plugin channels; and the answers to its own cookie requests.
- **The proxy tells an external instance the client's settings** at a move. A vanilla client sends them only when it first joins, and without them the instance assumes a view distance of 2 and no skin layers.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: one client packet, within the frame limit that the relay already had. Only the packets named above are decoded, by the generated decoders.
- Cost to a peer: a move is asked for only by an operator or a game instance, and one waits at a time.
- Silence: the login on the external instance and the wait for cookies end after the handshake timeout.
- Panics: none; a packet that cannot be read is carried to the instance.
- Default: only operators of the proxy can move from an external instance, and there are none until the admin names one.
- Logs: the instance's name and why it did not take a player, as at the first join.

## Consequences

- A move sends the same forwarded identity as a first join ([ADR i0272](i0272-forwarding-to-external-instances.md)). Without forwarding, a vanilla instance knows the player by their offline UUID, while the client keeps the UUID of its first login.
- Boss bars, titles and the tab list header of an external instance are left to the client's own reset at reconfiguration, since the proxy does not track them.
- A plugin of a Paper server moves a player on the `bungeecord:main` channel ([ADR i1192](i1192-moves-on-the-bungeecord-channel.md)).
