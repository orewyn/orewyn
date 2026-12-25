# i0895. Block based tests are read from the world folder

Status: accepted

## Context

Vanilla takes its test instances and their structures from data packs. orewyn loads no data packs, so only the built-in `minecraft:always_pass` ran ([ADR i0812](i0812-only-the-built-in-test-runs.md)). Loading data packs as a whole (tags, recipes, loot, the enabled list, `/reload`) is far more than a test needs.

## Decision

- The instance reads `datapacks/<pack>/data/<namespace>/{test_instance,structure}` of the default world's folder when an operator asks for a test, and hands the kernel a neutral `TestDefinition`. A saved structure in `generated/` wins, as in vanilla.
- The kernel places the structure and runs the test. A start block that triggered gives a signal through `vanilla:redstone`, which also reports the signal into a test block, so accept, fail and log blocks need no polling.
- **Save** writes a structure file under vanilla's keys.

## Consequences

- A change to a pack needs no restart. The read happens on the tick of the press.
- Only packs that are folders are read, every one counts whatever the enabled list says, environments change nothing, structures are neither turned nor filled with entities, and the powered state of a test block is not saved. Data packs as a whole replace this reader.
