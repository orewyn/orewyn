# ADR-0590. Plugins move to threads of their own before acts are held for them

## Context

Plugins run inside the tick, and this record fixes how they leave it. Holding an act until plugins answer is not enough while a plugin has one lock for all its calls: a tick would stop at the plugin's next reaction or system. Query rows are packed against what the plugin was last sent, so calls must run in the order in which they are packed.

## Decision

Each plugin gets an inbox and runs on threads of its own first; holding acts for decisions comes after.

- Calls that need no answer leave the tick first: reactions, systems, messages and the block hooks that run chains.
- Decide, the apply hook of a plugin's own event and a use of a claimed block stay in step until acts are held. A question about a station and a command that runs inside another stay in step longer.
- A call in step goes through the inbox too and keeps its place there.
- The tick waits for its answer for at most `plugin-limits.hard-deadline-ms`, the time in the queue included. Then the call is taken out of the inbox and counts as timed out, with the timeout result of each field. The handler that was in the way is not stopped; only its longer guard stops it.
- After such a timeout, further calls in step to that plugin count as timed out at once until that handler is finished, so one plugin costs a tick one deadline at most.
- The thread of the plugin packs the query rows when the call starts, from the published view ([ADR-0578](ADR-0578-plugins-read-a-published-view.md)).
- Once acts are held, a child event is an act of its own, raised when its parent has been applied and held, answered and applied as any other act. The parent finishes without it.
- The children of one parent are asked about at once and applied in the order in which they were raised. Their own children have no order among each other.
- A child keeps its parent, chain and depth, so `events.max-child-depth` and the inspector see them.
- A plugin hears of the parent before the child. One that needs the outcome of a child does the rest of its work in the apply hook or the reaction of the child; a parent is never held for a child.

## Consequences

While decisions stay in step, a slow handler can cost a tick up to the hard deadline and lets the timeout result decide more often.
