# 0068. Contract calls between scopes run in one documented order, without Wasmtime async

Status: accepted

## Context

A region copy that calls a contract of an instance-scope plugin, or of a copy of another region, would race when regions tick in parallel: the callee may be running on another thread, and the order of calls would depend on timing. The milestone prompt proposed queued calls that suspend the caller with Wasmtime async at a barrier, and answer in the order (region key, plugin ID, call sequence number).

## Decision

- A call from a copy at region scope to a plugin that is not in its own region runs on the callee's thread in a fixed order: the order of (world, region key, plugin ID) of the callers, and the order of the calls inside each caller. The host gets this order by making one lane of all the copies of plugins that can reach each other through contracts (the connected group of `requires`, `optional` and `provides`) when that group has a copy outside region scope ([ADR 0073](0073-lanes-and-snapshot-phases.md)). Lanes of other groups still run in parallel.
- A call counts as one round of its caller. A copy that makes more than `tick.max-call-rounds` (default 8) calls in one tick gets the error `call-rounds` from the rest, and the host logs the plugin.
- The time that a call spends in the callee is not charged to the caller's deadline: the caller's deadline moves by that time (the host counts it in epochs of the engine).
- A handle that does not belong to the caller's region returns `outside-region` (see the scopes design). A call without a routable handle needs a provider with one copy, which is the instance copy.

## Why not Wasmtime async

The host runs Wasmtime synchronously, and the whole host API (the epoch deadlines, the cells, the trap counting) assumes a call that runs to its end. Async fibers would suspend a caller and resume it on another thread, and every lock and thread-local that the host holds across a call would need a review. The documented order is the same as the one that the async design gives, and the lanes give it without suspending anything.

`ponytail:` the upgrade path is Wasmtime async: a caller suspends at its first queued call, the barrier runs the callee, and the caller resumes in the next round. The order, the error value and the limit stay as they are, so no plugin changes.

## Consequences

Calls from region copies to instance providers are serial: a provider that many regions call is a bottleneck, as in the design. Calls give the same answers on 1 and on 8 workers (a test). The per-call round count is coarser than the barrier rounds of the prompt: a caller that makes eight independent calls uses eight rounds here. Recorded as a change from the prompt in the parallel regions report.
