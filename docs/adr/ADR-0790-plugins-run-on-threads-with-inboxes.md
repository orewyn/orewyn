# ADR-0790. Plugins run on threads of their own, each lane with an inbox

## Context

Plugins move out of the tick in steps ([ADR-0590](ADR-0590-plugin-threads-come-before-held-acts.md)), and every call to one is already a message ([ADR-0661](ADR-0661-a-call-to-a-plugin-is-a-message.md)). This replaces the lanes on the workers of [ADR-0060](ADR-0060-lanes-and-snapshot-phases.md).

## Decision

- A pool of `plugins.threads` threads runs the plugins, beside the thread of the ticks and at a lower priority than it, but a higher one than the threads of the chunks. The plugins that can reach each other through contracts form a lane with one inbox. Its calls run one at a time, in the order in which they were posted.
- A phase posts all its calls and then takes the answers in plugin-ID order. A thread packs the query rows of a call when the call starts, from the view that the phase published.
- The tick waits for every answer. For a call in step ([ADR-0649](ADR-0649-a-call-in-step-never-keeps-the-tick.md)) it waits at most `plugin-limits.hard-deadline-ms` from the post. Then the call leaves the inbox or its answer is dropped, and until the handler that ran at that moment has ended, a further call in step to the lane is not posted and counts as late at once. The handler is not stopped.
- A late call is no trap and counts for no pause. Each field of an event takes its timeout result.
- A claim call has the blocks of its world behind a lock that the tick and the thread share, from the post on. The tick is waiting meanwhile, so this is the same as lending them when the call's turn comes. A late call loses them.
- A call traps at `plugin-limits.hang-deadline-ms`, 10 seconds by default, and never at the hard deadline. A plugin that asks for a higher hard deadline has a hang deadline of at least that.
- Save, prepare, migrate, commit, restore, pause and stop go through the inbox. What only reads how a plugin is, such as its traps and its memory, never waits for a handler.
- Replays run plugins in step: the tick waits for every call however long it takes. The harness sets a hard deadline above the hang deadline, which does the same.

## Consequences

- Behaviour changes only for a call that is too slow. Its handler goes on: what it queues later is still applied, and what it sets in a claimed block is refused.
- A call that is not in step, and a phase of save or reload, still waits for a handler in the way, up to its hang deadline.
- With one plugin thread, a slow handler holds up every lane, and the calls in step of other plugins can be late.
- The mobs of a plugin are still asked on the tick thread, and wait up to 5 seconds while a late handler of that plugin runs.
- Waking a thread costs a tick some microseconds for each lane with a call.
