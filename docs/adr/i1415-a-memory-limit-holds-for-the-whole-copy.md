# i1415. A memory limit holds for the whole copy

Status: accepted

## Context

`memory-mib` bounded each linear memory of a copy, so a component with k core modules got k times the limit. The pooled instances, memories and tables were shared with no cap for one component. A call could make the host copy up to 128 MiB out of a plugin, whatever the plugin's limit (CWE-770).

## Decision

- The store's limiter adds up all linear memories of a copy and traps a growth that passes `memory-mib`.
- The hostcall fuel of a store is the memory limit, at most Wasmtime's default of 128 MiB. Wasmtime counts what it copies out of a plugin, arguments and results, before it reserves it.
- A component has at most 8 core instances, 2 memories and 4 tables. The pool holds that share for every copy. A component of `cargo orewyn build` has 3, 1 and 2.

## Consequences

- A component over its share does not load. A plugin composed of more than two modules with a memory of their own must merge them.
- In a call without static types each element costs the size of a host value, 48 bytes, so a byte list of such a call is at most about 1.3 MiB at the default limit (2.7 MiB before). `host:database/query` gets static types, because a request can be larger. Calls with static types ([ADR i0337](i0337-calls-have-static-types.md)) cost one byte for each byte.
- The pool reserves address space for more tables than before.
