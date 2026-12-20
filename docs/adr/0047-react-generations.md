# 0047. React generations

Status: accepted

## Context

A react handler can raise events, and those can raise more. A loop must not stall the tick.

## Decision

An event raised in Reacting runs after the current chain completes, in the same tick. Each pass of such events is one generation. After `events.max-child-depth` generations in one tick, the rest move to the next tick and the host logs it. Rejected: cancelling them.

## Consequences

A react loop costs a bounded amount of work for each tick and still makes progress. Events can reach players one tick later.
