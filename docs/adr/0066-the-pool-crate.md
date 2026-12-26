# 0066. The work-stealing pool is rayon, pinned, behind one module

Status: accepted

## Context

The parallel regions milestone runs regions and plugin copies in parallel on a work-stealing pool. The pool must not change any result, must start no thread outside one module (so that a lint can enforce it), and must be absent when `workers = 1`.

## Decision

- The pool is `rayon` (`=1.12.0`, MIT or Apache-2.0). It is a small, widely used work-stealing pool with scoped parallel iterators that keep the order of results (`par_iter().map().collect()` returns items in input order). We use no global pool: the kernel builds one `rayon::ThreadPool` with `workers` threads and calls `install` on it.
- The threads are started through `ThreadPoolBuilder::spawn_handler`, in the module `orewyn::kernel::tick::pool`, which is the only place where the kernel starts a thread. The kernel thread, the epoch thread of the host, the inspector and recorder writers also start through helper functions of that module, so that clippy's `disallowed-methods` can reject `std::thread::spawn` and `Builder::spawn` elsewhere ([ADR 0071](0071-clippy-determinism-rules.md)).
- `workers = 0` means the number of available cores. `workers = 1` runs every phase on the tick thread with no pool ([ADR 0067](0067-the-single-worker-path.md)).
- A unit of work is a (region, phase) or a (plugin copy, batch). The pool maps a unit to a result. Results are always collected in the order of the units and applied in that order, so the time of the pool is the only thing that changes with the worker count.
- The job API for generation and lighting is not built: nothing in that milestone submits a job. The pool is a plain module with a `map` function so jobs can use it later (the overworld milestone).

## Consequences

One dependency, pinned, in `orewyn-kernel` only. Rayon's threads do not enter plugin code, because a plugin call is one unit and runs on the thread that took it.
