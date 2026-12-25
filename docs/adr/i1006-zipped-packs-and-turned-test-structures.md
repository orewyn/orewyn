# i1006. Game tests read zipped packs and turn their structures

Status: accepted

## Context

[ADR i0895](i0895-block-based-tests-are-read-from-the-world-folder.md) reads tests only from packs that are folders and places every structure unturned. Vanilla also reads zipped packs, and turns a structure by the `rotation` of its test and then by that of the test instance block.

## Decision

- A `.zip` in `datapacks/` is read with the `zip` crate, deflate only, one entry at a time and no further than a size limit. A zip that cannot be opened is logged and hides nothing of the other packs.
- A test's structure is turned where it is placed, by the same code as a structure block's load.
- **Save** writes the box as it stands, turned, as vanilla does.

## Consequences

- A pack is opened again for each file that is asked for, which is only when an operator asks for a test or a structure.
- Structure blocks load the structures of zipped packs too.
- Saving a turned test and running it again turns it a second time, as in vanilla.
