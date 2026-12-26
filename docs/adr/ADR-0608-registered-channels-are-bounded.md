# ADR-0608. The registered channels of a client are bounded and shared

## Context

A client must not make the instance hold much memory through `minecraft:register` ([ADR-0091](ADR-0091-client-information-and-latency.md)).

## Decision

- A channel name is kept only when it is a valid identifier of at most 128 bytes. With at most 128 channels, a client holds at most 16 KiB of names.
- `ClientInfo.channels` is shared between its copies, so a settings change queues a pointer to the list and not the list. The bytes of a replay and of a link between instances hold the list.

## Consequences

A plugin does not see a longer name or one that is not an identifier, which a vanilla client cannot send. A link between instances sends the list with each change, bounded by the 16 KiB.
