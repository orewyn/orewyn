# ADR-1989. A plugin sends its writes, events and log lines when it makes them

## Context

Component writes, raised events and log lines came back from a call with its decisions, so a handler that ran long or trapped kept or lost them all, and nobody saw them until it returned. All other changes already left at the line that made them.

## Decision

- The interface `orewyn:plugin/send` has `write`, `raise` and `log`. Every plugin may import it, with no permission. The output of a call holds only decisions and the verdict of an apply hook. `orewyn:plugin` is now 0.5.0.
- What is sent waits in the queue of the kernel. After a call, the kernel applies it at once, so the next phase reads the writes and a raised event keeps its parent, chain and depth. While a handler still runs, the kernel applies it at the next intake: at the start of a tick, between two steps, before the packets are sent and between two ticks. An event raised then runs in the next tick.
- A push wakes the kernel thread between two ticks. When nothing waits, an intake reads one flag.
- An intake takes at most 256 changes and 256 sent things of each plugin, and the rest waits. A plugin has at most 4096 sent things and 16 MiB waiting.
- Only the plugin's own tick call may write or raise. A decide handler, a contract call, a block or state hook and a spare copy get an error at the call. A job may only log, and raise the event that is its answer.
- What a tick leaves in the queue does not wake the kernel: the next tick takes it, at the same place in a replay.
- A native plugin returns writes and events from its call, and the kernel applies both ways alike.

## Consequences

- A handler that traps has still changed what it sent before the trap. A change that must be all or nothing goes in one call, such as a batch of blocks or one `write` for one column.
- The check of an apply hook has to come before what it sends: a failed check no longer takes a write or a raised event back.
- A package built against `orewyn:plugin@0.4.0` does not load, and the log says to rebuild it.
- A call that is not in step still keeps the tick waiting, so a client sees what its handler sent only after it returns (#1993).
- A write of a handler that the tick gave up is checked against the rows of its last call.
