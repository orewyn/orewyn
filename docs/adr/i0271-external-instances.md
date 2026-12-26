# i0271. External instances are logged in by the proxy and then carried

Status: accepted

## Context

A proxy should route players to Paper and vanilla instances, which speak the Java protocol and not the cluster link ([external instances milestone](../milestones/external-instances.md)). The proxy has already logged the player in with the client when it knows where the player goes.

## Decision

- `cluster.external` names the instances. A proxy plugin picks one by name in the login event, as it picks a game instance ([ADR i0269](i0269-plugins-on-a-proxy.md)). A name in `cluster.games` cannot be one of them too.
- The proxy logs in to the instance as the client would, offline and with the player's name, before it ends the client's login. The client gets the profile and the session ID that the instance answers with, so both sides agree on the player's UUID. A refusal of the instance reaches the player as it was written.
- After the login the edge carries whole frames both ways and decodes none. Each side compresses with its own threshold. The module is `edge/states/external`, so only the edge knows the packets ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)).
- The proxy still holds what is its own: the session check, its bans and whitelist at login, its plugins' login event, one connection for each player, and the packet budget of each client.
- `online-mode` of the instance must be off. An encryption request ends the login with a message that says so.

## Consequences

- Any server of the same Java version works, with no entity or registry rewriting.
- Without forwarding, the instance sees the proxy's address and gives the player an offline UUID and no skin. Forwarding came later ([ADR i0272](i0272-forwarding-to-external-instances.md)).
- The proxy does not see what a player does there: its player list, chat and bans in play do not reach an external instance. The server list of the proxy counts these players but does not name them.
- The proxy does not know which state a carried client is in, so a second login of the player or a shutdown of the proxy closes the connection without a reason. [Switching](i0273-switching-to-external-instances.md) reads the state, so a later change can give one.
- A player moves off the instance as [ADR i0273](i0273-switching-to-external-instances.md) says, for which the proxy reads a few of the packets it carries.
- Each frame is decompressed and compressed again. When both thresholds are equal, the bytes could pass unread; do that if the benchmark of the external instances milestone shows the cost.
- A player whom no plugin routes goes to a game instance, so a proxy still needs one.
