# 0204. Unsigned chat, delivered as system messages

Status: accepted

## Context

A vanilla client signs chat. Checking and relaying signatures needs the players' session keys, the message chain and the client's record of the messages it last saw. The [chat and commands milestone](../milestones/chat-and-commands.md) does not enforce signatures.

## Decision

- orewyn does not check, keep or relay chat signatures. A signed message is read like an unsigned one.
- Every message reaches its recipients as a `system_chat` packet. The join packet says that secure chat is not enforced. The config key `enforce-secure-chat` exists only to refuse `true` with a reason.
- The line is made from a format, `<{name}> {message}` by default. Player text is put into the format as plain text and is never read as markup.
- Chat is the event `orewyn:player/chat`: `cancel` (veto), `message` and `format` (value), `recipients` (set operations, every player by default). Delivery goes through one kernel function that takes the recipients.
- The edge applies vanilla's limits before the kernel sees a message: 256 characters, no section sign or control character, and the spam counter (20 for each message, falling by 1 a tick, disconnect at 200; operators are exempt).

## Consequences

- No session keys, message chains or acknowledgements to keep.
- Players cannot report a message to Mojang, and the client shows the messages as system messages, so its setting that hides player chat does not hide them.
- A cluster can carry chat by giving the one delivery function a wider set of recipients.
