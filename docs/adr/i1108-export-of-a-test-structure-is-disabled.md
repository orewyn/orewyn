# i1108. Export of a test structure saves it and says that exporting is disabled

Status: accepted

## Context

The screen of a test instance block has an **Export** button. In vanilla's code it saves the structure and then writes it as SNBT to a folder for the developers of the game. That folder is `StructureUtils.testStructuresTargetDir`. The 26.4.1 server jar reads the field in `StructureTemplateManager` and never sets it, so on a vanilla server the button saves the structure, answers `Test structure exporting is disabled` and writes no SNBT. The sub-commands `/test export`, `exportclosest`, `exportthese` and `exportthat` exist only in a development build (`DevUtil.IS_RUNNING_IN_IDE`), which the server jar never turns on.

Issue #1046 asked that **Export** writes SNBT. orewyn today saves nothing and answers that it was unable to save.

## Decision

orewyn does as a vanilla server does.

- **Export** saves the structure as **Save** does, to `<world>/generated/<namespace>/structure/`. Then the player reads `Test structure exporting is disabled`, a literal text in red.
- If the save fails, the player reads only why, as after **Save**.
- orewyn writes no SNBT file, has no setting for it, and has no `/test export` sub-commands.

## Consequences

- The button needs no file writer, path or config key of its own, so it adds nothing to the security review.
- A map maker who wants SNBT converts the saved `.nbt` file with a tool, as with a vanilla server.
- Structure blocks have no export either, so the SNBT export that [ADR i1029](i1029-structure-blocks.md) expected does not come.
- If admins ask for text files, that is a feature of orewyn's own and gets its own issue.
