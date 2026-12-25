# i1006. Game tests read zipped packs and turn their structures

Status: accepted

## Context

[ADR i0895](i0895-block-based-tests-are-read-from-the-world-folder.md) reads tests only from packs that are folders and places every structure unturned. Vanilla also reads zipped packs, and turns a structure by the `rotation` of its test and then by that of the test instance block.

## Decision

- A `.zip` in `datapacks/` is read with the `zip` crate, deflate only, one entry at a time and no further than a size limit. A zip that cannot be opened is logged and hides nothing of the other packs.
- The instance turns the structure, positions and block states, with the state turning of world generation, and the kernel places the result.
- **Save** turns the box back before it writes the file. Vanilla writes the box as it stands, so that its next run turns a turned test a second time.

## Consequences

- A pack is opened again for each file that is asked for, which is only when an operator asks for a test.
- The first turned structure of a run of the instance reads the block report on the tick.
