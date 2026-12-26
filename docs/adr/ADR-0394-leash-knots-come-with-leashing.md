# ADR-0394. A leash knot exists only for a led mob and is not saved

## Context

Vanilla makes a knot only to tie a led entity to a fence, discards it when nothing is tied to it, and never saves it.

## Decision

- A lead on a fence makes a knot only for what the player leads. orewyn never places an empty one.
- orewyn never saves a knot. The leashed mob saves the fence position, and the knot is made again when it loads.
- The entity file codec keeps its `LeashKnot` family, so a knot in a file is read and written back unchanged ([ADR-0167](ADR-0167-entity-and-poi-files-and-the-coverage-table.md)).
