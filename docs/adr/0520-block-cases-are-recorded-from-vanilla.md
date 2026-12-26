# 0520. Block cases are recorded from vanilla and played on an instance

Status: accepted

## Context

Placement and neighbour rules of `vanilla:blocks` were checked against a table that was written by hand (`tests/blocks/table`), so a rule that was read wrongly was also tested wrongly. Fluids, fire, growth and falling blocks (fluids and portals milestone) need the same kind of check, also tick by tick. ADR 0133 allows recorded vanilla results as test data, and the circuit cases already use it.

## Decision

- A block case is one JSON file in `crates/orewyn/tests/vanilla/blocks/cases/`: blocks that are there at the start, then steps. A step is a click with an item or the empty hand on a face of a block (`use`), a creative break (`break`), ticks of scheduled block ticks (`step`), or one random tick tried many times (`random`).
- `cargo xtask behaviour-record` plays them in vanilla with `crates/orewyn/java/BlockOracle.java` and commits, for each step, the blocks of the area that changed, or for `random` every outcome that one tick had.
- One runner, `orewyn/tests/it/block_cases`, plays each case on an instance of its own with a creative test client and compares the whole area that the client sees after each step. For `random`, each of our outcomes must be among vanilla's: random positions and sources are not vanilla's ([ADR 0281](0281-scheduled-and-random-ticks.md)).
- Scheduled and random block ticks can be frozen and run one at a time (`Pace::freeze_block_ticks`, `step_block_ticks`), like vanilla's `/tick freeze`. The recorder is frozen too, so a delay counts the same on both sides and no case depends on timing.
- A case names in `ignore` the properties that vanilla draws at random, such as the age of a new vine head.
- A test fails when a family of `coverage.txt` has no block in any recording.

## Consequences

A new rule is checked by adding a JSON file and recording it. A case only asks for what a client can do: the recorder refuses a click out of reach. The runner sees blocks only, not block entities or items. A case cannot yet sneak past a chest or a hanging sign, because a placement does not say whether the player sneaks.

The six questions of the [security standards](../design/security.md): the two controls of `Pace` are reached only from code that embeds the instance, not from a packet, a plugin, a command or a config key. Frozen ticks wait in the queue that already holds at most one tick for each position and block.
