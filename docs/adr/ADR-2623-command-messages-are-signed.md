# ADR-2623. Command messages are signed and relayed as chat is

## Context

[ADR-2622](ADR-2622-signed-chat-is-relayed.md) relays signed chat, but `/msg`, `/say`, `/me` and `/teammsg` still reached their readers unsigned. A vanilla client signs every argument of the type `minecraft:message`.

## Decision

- The edge keeps the command tree that it sent its client. It finds the message argument of a command line in that tree, as the client does, and checks its signature on the chain of the player. A kernel round trip would reorder the chain.
- With `chat-signing = "require"`, a line with a message argument and no valid signature does not run, and the player gets `chat.disabled.invalid_command_signature`.
- The command reaches the kernel with the message. The built-in `msg`, `say` and `me` take `minecraft:message` and send it under vanilla's chat types.
- A plugin gets the ID of the message with its command and sends it on with `relay` of `host:players/message`, which takes one of vanilla's six command chat types. The kernel keeps the newest 1024 messages; a plugin never holds a signature.
- A text that differs from the signed one goes out as `disguised_chat` under the same chat type, never with the original.

## Consequences

A message that a command waits on a name lookup for, and one to a player on another instance, arrive unsigned. A player gets the messages of one sender signed only in the order they were signed: one that a plugin sends later than a newer one is unsigned.
