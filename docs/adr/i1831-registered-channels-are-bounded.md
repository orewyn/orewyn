# i1831. The registered channels of a client are bounded and shared

Status: accepted

## Context

`minecraft:register` kept up to 128 names of any length, and each change of the client's settings copied them into the presence queue of the kernel. One client could make the instance hold megabytes in configuration and gigabytes in play ([ADR 0114](0114-client-information-and-latency.md)).

## Decision

- A channel name is kept only when it is a valid identifier of at most 128 bytes. With at most 128 channels, a client holds at most 16 KiB of names.
- `ClientInfo.channels` is shared between its copies, so a settings change queues a pointer to the list and not the list. The bytes of a replay and of a link between instances are the same as before.

## Consequences

A plugin no longer sees a longer name or one that is not an identifier, which a vanilla client cannot send. A copy of `ClientInfo` costs little, whatever the client registered. A link between instances still sends the list with each change, bounded by the 16 KiB.
