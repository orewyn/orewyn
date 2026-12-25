# i0337. Calls between plugins and the host have static types

Status: accepted

## Context

A call with Wasmtime's dynamic values builds a `Val` for each argument and result: a handle is a list of two named fields, a `list<u8>` is one `Val` for each byte. [ADR 0161](0161-contract-calls-with-bytes-are-typed.md) gave static types to the few shapes that carry bytes. Every other call still paid for the values, for two `String`s to find the export again, and for a list of its parameter types.

## Decision

A table of signatures in `plugin/host/typed/` names the parameter lists that contracts use most. A function whose parameters are in the table and that returns `result<T, string>`, with `T` one of the kinds of the table, is called with static types: an export of a provider with `Func::typed`, an import of the host or of another plugin's contract with `func_wrap`. Which signature a function has is decided once, when the import is linked or the export is first called. Any other signature goes the dynamic way, with the same result.

The export of a provider is kept by contract and function and is found without a copy of the names. Whether a function of a contract is read-only is decided at link time. A check of a handle reads the handle table without copying what the handle refers to.

`orewyn-witgen` does not generate the typed calls: a table of shapes also covers the contracts that a plugin defines in its own WIT, which the host is not built with.

## Consequences

A contract call to a WebAssembly provider costs less than half of what it did ([performance](../design/performance.md)), and a host call with no string, list or record of names allocates nothing for its arguments. A new signature works without a change to the host, only slower, until a row of the table names it. Each row costs compile time, so the table holds what contracts use and not every combination. Upgrade path: generate the rows of the host's own contracts from the WIT.
