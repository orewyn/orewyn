# ADR-2622. Signed chat is relayed as vanilla relays it

## Context

[ADR-0155](ADR-0155-unsigned-chat.md) sends every chat line as a `system_chat` packet, so players cannot report a message, the client cannot hide it and a vanilla client warns that chat cannot be verified. The [decision on issue 434](https://github.com/orewyn/orewyn/issues/434) is to relay signatures before version 1.

## Decision

orewyn keeps and checks chat sessions and message signatures as the vanilla 26.4.1 server does, and relays them. This replaces the first two points of the decision of ADR-0155, and the payload of its event. Its format, limits and recipients stay.

What each reader gets:

- A signed message goes out as `player_chat` with the signature. A format that a plugin changed travels in an inline chat type and its names.
- A message whose text a plugin replaced goes out as `disguised_chat`, never with the original. A format that does not hold `{message}` exactly once counts as a replaced text.
- A message of a player without a chat session goes out as `player_chat` without a signature.
- A line from another instance of the cluster goes out as `disguised_chat`. The link does not change.

The config key `chat-signing` replaces `enforce-secure-chat`:

- `require`, the default: a player without a valid key cannot chat, while the instance is in online mode and Mojang's public keys can be read. Otherwise it acts as `relay`.
- `relay`: signatures are relayed, and players without a key can chat.
- `off`: every line is a `system_chat` packet, as before.

The state of each client (the next message index, the signature cache and the messages it last saw) lives in the edge, so on the proxy in a cluster. The kernel carries a signed message as data that it does not read. Only the edge and the protocol crate know the packets.

The payload of `orewyn:player/chat` is a record with the text, whether the message is signed, and its ID.

## Consequences

A player who blocks another still sees that player's lines when a plugin replaced their text or when they come from another instance. The instance fetches Mojang's public keys, and each connection holds two bounded memories: the signatures the client knows and the messages it has not acknowledged.
