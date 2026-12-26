# ADR-0431. Block based tests are read from the world folder

## Context

Vanilla takes its test instances and structures from data packs. Loading data packs as a whole is far more than a test needs.

## Decision

- The kernel has the built-in test `minecraft:always_pass`.
- When an operator asks for a test, the instance reads `datapacks/<pack>/data/<namespace>/{test_instance,structure}` of the default world's folder and hands the kernel a neutral `TestDefinition`. A saved structure in `generated/` wins, as in vanilla.
- The kernel places the structure and runs the test. A start block that triggered gives a signal through `vanilla:redstone`, which also reports the signal into a test block, so accept, fail and log blocks need no polling.
- **Save** writes a structure file under vanilla's keys.

## Consequences

- A change to a pack needs no restart. The read happens on the tick of the press.
- Every pack counts, whatever the enabled list says.
- The powered state of a test block is not saved.
