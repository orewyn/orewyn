# i1184. Private messages across instances go through the service instance

Status: accepted

## Context

`msg`, `tell` and `w` found only players of one game instance. [Chat](i1156-chat-goes-through-the-service-instance.md) already crosses the cluster through the service instance, but a private message has one reader and its sender is told whether it arrived.

## Decision

- **The service instance knows who is online where.** Each game instance sends it the names of its players, all of them, on each link and when they change. The service instance keeps them in memory and drops them with the link.
- **A name that no player of the instance has goes to the service instance.** It passes the message to the game instance that has the name, without regard to case, and answers the sender's instance whether one did. The sender reads the vanilla confirmation or "No player was found" then, a moment later.
- **A player of the own instance comes first**, with the vanilla behaviour and no trip over the link.
- **Without a link** the sender is told at once that no player was found. Nothing is stored or sent later.
- **Only players whisper across instances.** A later answer cannot reach RCON. A selector names players of its own instance.
- The messages share the queues and the path of cluster chat. A received one is an input of the tick. The link protocol is version 15.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a link message of 8 MiB at most, only between instances with certificates of the cluster.
- Cost to a peer: a game instance can show a line to any player of the cluster, as it can through chat. The service instance keeps one list of names for each linked game instance.
- Silence: the link's handshake and idle timeouts.
- Panics: a message that cannot be decoded ends the link.
- Default: nothing to configure.
- Logs: the text of a private message is not logged by the service instance. A recorded tick holds it, with secrets redacted as in chat.

## Consequences

- A player who joined a moment ago can be unknown to the other instances for a tick.
- A link that falls 256 lines behind loses messages whose senders were told that they arrived.
- Two players of one name on two instances are one to the service instance, which picks one of them.
- Tab completion offers only the players of the own instance.
