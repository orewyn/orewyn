# 0067. One worker runs on the tick thread with no pool

Status: accepted

## Context

A one-core machine pays for a pool with thread hand-offs and atomics, and gets nothing back. The behaviour and benchmark numbers of the benchmark tool milestone must not move with one worker and no region-scope plugin.

## Decision

- `workers = 1` calls the unit closures one after another on the tick thread, in order. No pool is built, no channel between threads is used and no atomic is touched on the hot path.
- The single-worker path and the pool run the same phase code. They differ only in `Pool::map`: one is a `for` loop and the other `par_iter`. A phase never knows which it runs on.
- Phases are written so that a unit reads a snapshot and returns a result, and the host applies the results in unit order. Thus a phase gives the same result in both paths. The tests run the same scenario at 1, 2, 4 and 8 workers and compare outputs and replay hashes.

## Consequences

The phase barrier of the single-worker path is the end of a loop. A plugin call that reads what an earlier plugin call wrote in the same phase no longer sees it: reads come from the state at the start of the phase, and writes apply when the phase ends, in plugin-ID order. This is the rule of the Decide phase since the event pipeline milestone; the parallel regions milestone applies it to React and system calls too, so that a pool cannot change what a call sees.
