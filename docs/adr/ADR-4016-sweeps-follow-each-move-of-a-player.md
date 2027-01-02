# ADR-4016. The sweep follows each move of a player

## Context

Issue #4016: [ADR-3716](ADR-3716-blocks-hear-of-what-passed-through-them.md) sweeps a straight line from the last look to where an entity is at the end of the tick. A player's client can send two moves that arrive in one tick. The line then cuts the corner, and a tripwire on one of the two legs is not tripped. A move can also be taken in between the steps of a tick, after the sweep of that tick. Vanilla checks the blocks on each move.

## Decision

The kernel keeps the places that each player's moves took it to since the last sweep, at most 8, including those of moves that a later one replaces before it applies. The sweep of a player goes through them in order. Other entities keep the one straight line.

## Consequences

A wire on the way of a player trips however its moves fall into ticks. A move is still a straight line, where vanilla follows it axis by axis. Past 8 moves between two sweeps, the sweep goes straight from the seventh place to the last.
