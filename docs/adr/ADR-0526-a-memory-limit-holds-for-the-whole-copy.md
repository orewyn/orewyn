# ADR-0526. A memory limit holds for the whole copy

## Context

A limit on each linear memory lets a component with many core modules take a multiple of `memory-mib`, and a call can make the host copy far more out of a plugin than the plugin's limit.

## Decision

- The store's limiter adds up all linear memories of a copy and traps a growth that passes `memory-mib`.
- The hostcall fuel of a store is the memory limit, at most Wasmtime's default of 128 MiB.
- A component has at most 8 core instances, 2 memories and 4 tables. The pool holds that share for every copy.
- `host:database/query` has static types ([ADR-0313](ADR-0313-calls-have-static-types.md)).

## Consequences

- A component over its share does not load; one composed of more than two modules with memories of their own must merge them.
- In a call without static types each element costs 48 bytes, so a byte list of such a call is at most about 1.3 MiB at the default limit.
