# i0625. Leash knots come with leashing

Status: accepted

Moves leash knots out of the [entities milestone](../milestones/entities.md) and into the [passive mobs milestone](../milestones/passive-mobs.md).

## Context

Issue 190 was to place, show and save leash knots together with armour stands, item frames and paintings. The vanilla 26.4.1 server jar says that a knot is not an entity of that kind:

- `LeadItem.useOn` on a fence passes when no leashable entity near the fence is held by the player. It makes a knot only to tie such an entity to it, and discards a new knot when nothing could be tied.
- `LeashFenceKnotEntity.notifyLeasheeRemoved` discards the knot when nothing is tied to it any more.
- The type `leash_knot` is built with `noSave()`, so it is never written to an entity file. The leashed entity stores the position of the fence under `leash`, and `Leashable.restoreLeashFromSave` gets or creates the knot when that entity loads.

orewyn has no leashing yet. Only the command `/summon` makes a knot with nothing tied to it in vanilla, and it does not outlive a restart.

## Decision

- Leash knots are built with the behaviour `leashing` of the passive mobs milestone (issue 212), not with issue 190.
- A lead on a fence makes a knot only for what the player leads, as in vanilla. orewyn never places an empty one.
- orewyn never saves a knot. The leashed entity saves the fence position, and the knot is made again when that entity loads.
- The entity file codec keeps its `LeashKnot` family, so a knot in a file is still read and written back unchanged ([ADR 0221](0221-entity-and-poi-files-and-the-coverage-table.md)).

## Consequences

- Issue 190 finishes without leashing, and everything it still names can be placed, saved and opened in vanilla.
- Until leashing exists, a lead does nothing on a fence.
- The hanging entities of issue 190 check that their block still holds them. Leashing reuses that check for the fence of a knot.
