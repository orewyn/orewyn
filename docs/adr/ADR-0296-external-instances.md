# ADR-0296. External instances are logged in by the proxy and then carried

## Context

A proxy routes players to Paper and vanilla instances, which speak the Java protocol and not the cluster link. The proxy has already logged the player in when it knows where the player goes.

## Decision

- `cluster.external` names the instances. A proxy plugin picks one by name in the login event ([ADR-0295](ADR-0295-plugins-on-a-proxy.md)). A name cannot be in both `cluster.games` and `cluster.external`.
- The proxy logs in to the instance as the client would, offline and with the player's name, before it ends the client's login. The client gets the profile and the session ID that the instance answers with, so both sides agree on the player's UUID. A refusal of the instance reaches the player as it was written.
- After the login the edge carries whole frames both ways. Each side compresses with its own threshold. The module is `edge/states/external`, so only the edge knows the packets ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)).
- The proxy still holds what is its own: the session check, its bans and whitelist at login, its plugins' login event, one connection for each player, and the packet budget of each client.
- `online-mode` of the instance must be off. An encryption request ends the login with a message that says so.

## Consequences

- Any server of the same Java version works, with no entity or registry rewriting.
- Without forwarding ([ADR-0297](ADR-0297-forwarding-to-external-instances.md)), the instance sees the proxy's address and gives the player an offline UUID and no skin.
- The proxy's player list, chat and bans in play do not reach an external instance. The server list of the proxy counts these players but does not name them.
- A second login of the player or a shutdown of the proxy closes a carried connection without a reason.
- Each frame is decompressed and compressed again.
- A player whom no plugin routes goes to a game instance, so a proxy needs one.
