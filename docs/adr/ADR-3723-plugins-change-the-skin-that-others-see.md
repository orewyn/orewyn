# ADR-3723. A plugin changes the skin that others see

## Context

Plugins want `/skin`, team uniforms and hidden identities. A client takes a player's skin from the profile in its tab list, as it takes the name ([ADR-3541](ADR-3541-a-nickname-is-the-name-that-others-get.md)).

## Decision

- `host:players/skin` gives a player one skin, until it is taken away, the player quits or the plugin that gave it stops. The last plugin wins.
- It has a permission of its own, since a skin can be used to pose as someone.
- A skin is the signed `textures` property as `ctx.look_up_profile` gives it. The host checks that the value and the signature are base64 and within the limits of an NPC skin. It does not check the signature: clients do, and show a default skin when it is wrong.
- Every other client gets a new tab list entry whose `textures` property is the skin, and the player spawned again, as for a nickname. Both share the code. The name, UUID, teams, outlines and hiding rules stay.
- The player's own client keeps its own skin, as it keeps its account name. To change it, the client needs a respawn into its world with all that a world change sends again.
- `ctx.client_info` and an NPC with the viewer's skin keep the skin that the player joined with.

## Consequences

- A player who runs `/skin` does not see the result on themselves. A plugin says so in its answer.
- Others see the player gone for one tick when the skin changes.
- A skin is not saved: a plugin that wants it to last sets it at each join.
