# ADR-2624. A plugin removes a signed message by its ID

## Context

The client can remove a signed message with `delete_chat`, which vanilla never sends. The edge holds the signatures, so only Orewyn can offer it to a moderation plugin ([decision 434](https://github.com/orewyn/orewyn/issues/434)).

## Decision

- `host:chat/moderate`, a permission of its own, has `delete`, which takes the ID that a chat or command event carries. A plugin never holds a signature.
- The kernel keeps the newest 1024 messages that it told plugins of. An unsigned message and one that is not kept are refused, each with its reason.
- Every player of the instance gets `delete_chat` with the whole signature: a client that does not show the message ignores it, and one signature needs no cache.

## Consequences

A message cannot be removed on another instance of the cluster, where it arrived unsigned. A message older than the newest 1024 stays.
