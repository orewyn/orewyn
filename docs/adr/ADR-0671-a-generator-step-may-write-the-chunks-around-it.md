# ADR-0671. A generator step may write the chunks around it

## Context

Features cross chunk borders. A generator that returns only its own chunk has to rebuild, for each chunk, every decoration that reaches it and every decoration before those.

## Decision

- A step of a status plan may be marked as writing its neighbours. It returns the chunk and each neighbour that it changed.
- A writing step waits while a chunk before its own in x then z order, whose writes would overlap its own, has not taken the step.
- A result is dropped, and the step runs again, when a chunk that it read has changed.
- Nothing that generation writes reaches a chunk at `full`. A chunk is served only when the chunks around it have reached the status of the last step below `full`.
- A plan may end with a step to `full`, which runs on a chunk before it is lit.

## Consequences

- Chunks depend on the order in which they were asked for, as in vanilla. One request on a new world gives the same chunks every time.
- Overlapping writing steps run one after another. Over a wide area they advance as a front, so fewer of them run at once than other steps.
- Unfinished chunks are saved with what was written into them.
- What a step would write into a chunk that an earlier version finished is lost, so a feature at such a border can be cut.
