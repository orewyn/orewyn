# i1685. Plugin threads come before held acts

Status: accepted. When #1593 is done, the order of child events in [the event pipeline](../design/events.md#event-state-machine) changes as said below.

## Context

Two issues take plugins out of the tick. #1593 holds an act until the plugins that decide on it have answered. #1595 gives each plugin an inbox and runs it on threads of its own. #1595 was blocked by #1593, but #1593 cannot keep its promise alone:

- Each call of a plugin goes through `PluginInstance::tick`, behind one lock for each plugin. If a decide call ran beside the tick, the tick would still stop at the next reaction or system of the same plugin.
- The rows of a query are packed as a change against what the plugin was last sent, so calls must run in the order in which they were packed.

A child event is a second problem. It runs all its states before its parent continues, and a held child would hold the parent too. In the code only one thing raises a child: the apply hook of an event that a plugin defines (`apply_hook` in `kernel/pipeline/apply.rs`). No event of the host has children. The hook has returned, and its writes are applied, before the child starts. So no parent uses the outcome of a child.

## Decision

**The order is #1594, #1595, #1593, #1686.** Each one is a pull request of its own. #1593 starts as soon as #1595 is merged, because the state between the two is the weakest one.

**#1595 moves what needs no answer:** reactions, systems, messages and the block hooks that run chains. Four kinds of call need an answer and stay in step until a later issue moves them:

| Call | Moved by |
|---|---|
| Decide | #1593 |
| The apply hook of a plugin's own event | #1593 |
| A use of a claimed block | #1593 |
| A question about a station, and a command that runs inside another | #1686 |

**A call in step goes through the inbox too**, and keeps its place there. A plugin that decides on a dig has already heard of the join before it. The rules until #1593 and #1686 are done:

- The tick waits for the answer for at most `plugin-limits.hard-deadline-ms`, the time in the queue included. After that the call is taken out of the inbox and counts as timed out, with the timeout result of each field. The handler that was in the way is not stopped: only the longer guard of #1595 stops it.
- After such a timeout, further calls in step to that plugin count as timed out at once, until it has finished the handler that was in the way. So one plugin costs a tick one deadline at most.
- The thread of the plugin packs the query rows when the call starts, from the view of #1594, and keeps what the plugin was last sent. The order in which the tick posts no longer matters to the rows.

**From #1593 on, a child event is an act of its own.** The parent finishes without it.

- The child is raised when its parent has been applied. It is held, answered and applied as any other act.
- The children of one parent are asked about at once and applied in the order in which they were raised: one waits until those before it are applied, cancelled or refused. Their own children have no order among each other.
- The child keeps its parent, its chain and its depth, so `events.max-child-depth` and the inspector work as before.
- A plugin hears of the parent before the child. Today it is the other way round.
- A plugin that needs the outcome of a child does the rest of its work in the apply hook or the reaction of the child. There is no way to hold a parent for a child, because nothing needs one.

## Alternatives

- **#1593 and #1595 as one change.** Nothing is built twice, but the pull request touches each event, each call and the scheduler at once, and cannot be checked in parts.
- **#1593 first, with one queue for each contract lane.** The tick still waits as soon as it calls a plugin that is deciding, and #1595 replaces the queue again.
- **Child events stay in step for good.** The order stays as it is, but the tick then waits for a plugin for ever, which the owner ruled out. Only events of plugins have children, so no vanilla order depends on it.

## Consequences

- #1595 meets "no tick waits" for a plugin that only reacts and runs systems. For one that also decides, a slow handler can cost a tick up to the hard deadline, as today, and lets the timeout result decide more often. #1593 ends that for decisions, #1686 for the rest.
- #1593 waits for #1594 and #1595, so acts are held later than planned.
- A plugin that relied on hearing of a child before its parent must change. #1593 is marked as breaking already, and its guide names this.
