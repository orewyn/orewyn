# ADR-3340. The longest waiting chunk is lit first

It adds to [ADR-0215](ADR-0215-block-changes-update-light-with-queues.md).

## Context

The chunks that wait to be lit as a whole were taken in position order, so one at a high position could wait without end. A generation step that wrote beside its own chunk made every lit chunk around that one wait, also when what it wrote could not change their light. So did water that flowed in shade near the edge of the loaded land, which was most of what queued chunks while players explored.

## Decision

- The chunks that wait are a queue: the one that has waited longest is lit first, and one that waits already keeps its place.
- A lighting provider says whether a change matters only to the sky light that falls straight down. Such a change is dropped where a block above the cell already takes from that light, which the kernel reads from the blocks, so it holds while the stored light waits.
- What a step writes beside its own chunk makes only those chunks wait that light from the changed blocks can reach, by the rule that already holds for the last step of a chunk.

## Consequences

- A chunk near a player does not go first. It waits for those that were queued before it.
- A lighting provider that says wrongly that a change cannot change light now leaves old light beside a generated chunk too.
- A change under the open sky still reads its column up to the top of the world.
