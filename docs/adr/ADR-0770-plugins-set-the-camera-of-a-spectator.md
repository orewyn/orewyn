# ADR-0770. Plugins set the camera of a spectator

## Context

A plugin that provides `spectate`, or that shows a game to who is out of it, has to give a player the view through an entity. Only a click and the built-in command did ([ADR-0323](ADR-0323-spectator-camera.md)).

## Decision

- `host:clients/manage` of [ADR-0089](ADR-0089-host-clients-and-the-setback-rule.md) has `set-camera(player, uuid)` and `reset-camera(player)`. They apply after the plugin calls of the tick, in order with the other changes of a client.
- They do what `/spectate` does. The player must be a spectator, goes to the target in any world, and follows it until a way out of ADR-0323.
- A player in another mode keeps its own view. The client would follow the camera in any mode, but the instance holds the position of a camera only for a spectator.

## Consequences

- The call does not say whether the view changed, and no event tells when it ends.
- A falling block has no UUID that the call finds.
