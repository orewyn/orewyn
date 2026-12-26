# ADR-0040. Bound the chains of events raised in React

## Context

A react handler can raise events that raise more, and a loop must not stall the tick.

## Decision

An event raised in Reacting runs after the current chain completes, in the same tick. Each pass of such events is a generation. After `events.max-child-depth` generations in one tick, the rest move to the next tick and the host logs it; they are not cancelled.

## Consequences

A react loop costs a bounded amount of work each tick, and events can reach players a tick later.
