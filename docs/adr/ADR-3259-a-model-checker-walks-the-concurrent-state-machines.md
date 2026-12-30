# ADR-3259. A model checker walks the concurrent state machines

## Context

Tests and replays check the orders that happen to run. An ordering bug in the link, the plugin scheduler or the merge of decisions then shows as a rare failure, or not at all.

## Decision

We use [`stateright`](https://docs.rs/stateright), as a dev-dependency only. A model is a unit test beside the code that it models, named `model_of_...`. It walks every reachable state breadth first, so a broken rule prints a shortest path of steps to it.

A model calls the code of the machine wherever that code has no socket, thread or clock. To make that possible, the steps of the lane inbox, the two decisions of the version handshake and the choice of what a failed apply check drops are plain functions.

Not `loom` or `shuttle`: they explore the schedules of real code, but need their own locks and channels in place of those of the standard library and tokio, inside the code that ships.

## Consequences

- A model proves its rules for its bounds only: so many dialers, messages, calls or plugins.
- The backpressure model counts what the queues and budgets of tokio hold. It follows `pump.rs` by hand, so a change there needs the same change in the model. The integration tests of the link run the real tasks.
- A rule about something that may never happen is checked as "no state is stuck", because the `eventually` rules of `stateright` can miss a path.
