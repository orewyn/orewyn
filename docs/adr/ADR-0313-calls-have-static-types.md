# ADR-0313. Calls between plugins and the host have static types

## Context

A call with Wasmtime's dynamic values builds a `Val` for each argument and result, and one for each byte of a `list<u8>`.

## Decision

A table of signatures in `plugin/host/typed/` names the parameter lists that contracts use most. A function whose parameters are in the table and that returns `result<T, string>`, with `T` one of the kinds of the table, is called with static types: a provider's export with `Func::typed`, an import of the host or of another plugin's contract with `func_wrap`. The signature is decided once, when the import is linked or the export is first called. Any other signature goes the dynamic way, with the same result.

The export of a provider is kept by contract and function and is found without a copy of the names. Whether a function of a contract is read-only is decided at link time. A check of a handle reads the handle table without copying what the handle refers to.

`orewyn-witgen` does not generate the typed calls, because a table of shapes also covers the contracts that a plugin defines in its own WIT, which the host is not built with.

## Consequences

A new signature works without a change to the host, only slower, until a row of the table names it. Each row costs compile time, so the table holds what contracts use and not every combination. `ponytail:` upgrade path: generate the rows of the host's own contracts from the WIT.
