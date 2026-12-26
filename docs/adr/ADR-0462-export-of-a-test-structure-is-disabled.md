# ADR-0462. Export of a test structure saves it and says that exporting is disabled

## Context

A vanilla server's **Export** button on a test instance block saves the structure and writes no SNBT, because only a development build has a folder for it.

## Decision

- **Export** saves the structure as **Save** does, to `<world>/generated/<namespace>/structure/`. Then the player reads `Test structure exporting is disabled`, a literal text in red.
- If the save fails, the player reads only why.
- orewyn writes no SNBT file, has no setting for it and no `/test export` sub-commands.

## Consequences

- A map maker who wants SNBT converts the saved `.nbt` file with a tool.
