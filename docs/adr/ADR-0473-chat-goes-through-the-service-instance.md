# ADR-0473. Chat of a cluster goes through the service instance

## Context

Chat has to reach the whole cluster. A proxy plugin cannot do it: `orewyn:player/chat` is an event of the game instance, and a proxy cannot say a line to the players of other proxies.

## Decision

- Game instances that share a service instance share their chat, with no plugin and no config.
- The line that the instance shows, after its chat plugins ran, goes over the service link. The service instance sends it to every other linked game instance, which shows it to all its players.
- A line whose recipients a plugin decided stays on its instance, so team chat, mutes and local chat stay as the plugin means them.
- Plugin clicks are taken out of a sent line; other clicks and hovers stay.
- A received line raises no chat event. It is an input of the tick, so a replay shows it without a cluster.
- Chat is not a write: it is not stored and skips the outbox. A line said while the link is down is not sent later.
- `say` and `me` stay on their instance.
- Security: only instances with certificates of the cluster link, and a message is at most 8 MiB. A game instance can make the others show any line. At most 256 lines wait for the link, and a link of the service instance falls at most 256 behind; what does not fit is dropped and logged. Each instance logs the lines that it shows.

## Consequences

A plugin that removes one recipient from every line keeps all chat on its instance.
