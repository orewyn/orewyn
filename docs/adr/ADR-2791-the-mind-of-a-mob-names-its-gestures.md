# ADR-2791. The mind of a mob names its gestures

## Context

The swing of an iron golem or the poppy that it offers are entity events of the client, not metadata, so the [looks](ADR-0726-the-provider-of-mobs-sets-how-they-look.md) of a mob cannot express them.

## Decision

The answer of `think` carries one `gesture`, a name from a closed list. The instance turns it into the entity event of the type, and shows nothing for a type that does not have it. A mind sends no event by number.

## Consequences

- A plugin cannot tell a client anything else that an entity event can, such as a death or the operator level of its own player.
- A new gesture is a new name in the list.
- A mob shows at most one gesture a tick. What rides something or is steered by a player shows none.
- The answers of `orewyn:mobs/api` hold one more field each, so a mob provider is built again with the new SDK.
