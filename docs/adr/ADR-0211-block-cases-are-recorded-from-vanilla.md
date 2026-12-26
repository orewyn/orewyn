# ADR-0211. Block cases are recorded from vanilla and played on an instance

## Context

A table of expected block states written by hand repeats a rule that was read wrongly.

## Decision

- A block case is one JSON file: blocks at the start, then steps. A step is a click with an item or the empty hand on a face of a block (`use`), a creative break (`break`), ticks of scheduled block ticks (`step`) or one random tick tried many times (`random`).
- `cargo xtask behaviour-record` plays the cases in vanilla and commits, for each step, the blocks of the area that changed, or for `random` every outcome that one tick had ([ADR-0104](ADR-0104-recorded-vanilla-results-as-test-data.md)).
- One runner plays each case on an instance of its own with a creative test client and compares the whole area that the client sees after each step. For `random`, each of our outcomes must be among vanilla's, as random positions and sources are not vanilla's ([ADR-0188](ADR-0188-scheduled-and-random-ticks.md)).
- Block ticks can be frozen and run one at a time (`Pace::freeze_block_ticks`, `step_block_ticks`), and the recorder is frozen too, so no case depends on timing. Only code that embeds the instance reaches these controls, not a packet, plugin, command or config key.
- A case names in `ignore` the properties that vanilla draws at random.
- A test fails when a family of `coverage.txt` has no block in any recording.

## Consequences

A case only asks for what a client can do: the recorder refuses a click out of reach. The runner sees blocks only, not block entities or items.
