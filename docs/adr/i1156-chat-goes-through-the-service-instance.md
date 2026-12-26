# i1156. Chat of a cluster goes through the service instance

Status: accepted

## Context

Chat has to reach the whole cluster ([cluster services milestone](../milestones/cluster-services.md)). The prompt puts it in a plugin with the `proxy` role. A proxy plugin does not see chat: `orewyn:player/chat` is an event of the game instance, and a proxy has no way to say a line to the players of other proxies.

## Decision

- The game instances that share a service instance share their chat. It needs no plugin and no config.
- The line that the instance shows, after its chat plugins ran, goes over the service link. The service instance sends it to every other linked game instance, which shows it to all its players. The link protocol is version 14.
- A line whose recipients a plugin decided stays on its instance. The plugin chose among the players that its instance has, so a team chat, a muted player or a local chat stays as the plugin means it.
- Plugin clicks are taken out of a line that is sent, as their numbers mean nothing to the plugins of another instance. Other clicks and hovers stay.
- A received line raises no chat event.
- Chat is not a write: it does not go through the outbox and is not stored. A line that is said while the link is down is not sent later.
- A received line is an input of the tick, so a replay shows it without a cluster.
- `say`, `me` and `msg` stay on their instance.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a link message of 8 MiB at most, only between instances with certificates of the cluster.
- Cost to a peer: a game instance can make the others show any line. What a player types is rate limited before it becomes one.
- Silence: the link's handshake and idle timeouts.
- Panics: a message that cannot be decoded ends the link.
- Default: nothing to configure. A game instance already trusts its service instance with player data.
- Logs: each instance logs the lines that it shows, as it logs its own chat.

The new queues are bounded: 256 lines that wait for the link, and 256 that a link of the service instance can fall behind by. What does not fit is dropped and logged.

## Consequences

- A plugin that removes one recipient from every line keeps all chat on its instance. Upgrade path: a cluster-scope chat event.
- Private messages across instances are not built.
