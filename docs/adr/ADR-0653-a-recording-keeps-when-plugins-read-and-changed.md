# ADR-0653. A recording keeps when plugins read and when their changes were applied

## Context

A replay runs the same plugins again ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)). Which view a plugin beside the tick reads, and at which point its changes are applied, depends on the threads.

## Decision

- For each call beside the tick a recording keeps which entries of the inbox it took, the number of the view that it started with, and the number of each view that it moved to or waited for.
- For each point where changes were taken in, it keeps which posts of which plugins were taken there. It does not keep the changes, because the plugin makes them again.
- In a replay a plugin runs on its thread as before, and a call starts with the view and the entries that the recording names. The tick publishes no new view before every recorded read of the current one has begun, and at a point it waits for the posts that the recording names there. A post that does not come is a difference, and the replay names the plugin and the point.
- What a plugin reads beside the views, and what depends on the time that passed, is recorded where it reaches the plugin.
- The harness runs plugins in step with the tick instead, unless a test asks for threads.

## Consequences

- A replay can be slower than the recording, because it waits where the recorded instance did not.
- A host function that reads live state of the kernel outside the view breaks replays, so such state belongs in the view.
