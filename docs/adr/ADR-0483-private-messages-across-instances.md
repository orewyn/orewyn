# ADR-0483. Private messages across instances go through the service instance

## Context

A private message (`msg`, `tell`, `w`) has one reader, who may be on another instance, and its sender is told whether it arrived.

## Decision

- Each game instance sends the service instance the names of all its players, on each link and when they change. The service instance keeps them in memory and drops them with the link.
- A player of the own instance comes first, with vanilla behaviour.
- A name that no player of the instance has goes to the service instance, which passes the message to the game instance that has the name, without regard to case, and answers whether one did. The sender then reads the vanilla confirmation or "No player was found".
- Without a link the sender is told at once that no player was found. Nothing is stored or sent later.
- Only players whisper across instances, not RCON. A selector names players of its own instance.
- The messages share the queues and path of cluster chat ([ADR-0473](ADR-0473-chat-goes-through-the-service-instance.md)). A received one is an input of the tick.
- Security: only instances with certificates of the cluster link, and a message is at most 8 MiB. The service instance does not log the text. A recorded tick holds it, with secrets redacted as in chat.

## Consequences

- A player who joined a moment ago can be unknown to the other instances for a tick.
- A link that falls 256 lines behind loses messages whose senders were told that they arrived.
- Of two players with one name on two instances, the service instance picks one.
- Tab completion offers only players of the own instance.
