# ADR-3197. A chat line stays on its instance when a plugin that picks its readers does not answer

## Context

[ADR-0473](ADR-0473-chat-goes-through-the-service-instance.md) keeps a line on its instance when a plugin decided its recipients. A call that fails or misses its deadline decides nothing, because `recipients` of `orewyn:player/chat` fails open, so the line went to the other instances too.

## Decision

When the call of a plugin that declares `recipients` fails or misses its deadline, the line stays on its instance.

## Consequences

- On its own instance the line still goes to every player that no other plugin removed.
- One slow call of such a plugin keeps that line from the other instances, also when the plugin would have let it pass.
- A paused plugin is not called, so it does not keep a line on its instance.
