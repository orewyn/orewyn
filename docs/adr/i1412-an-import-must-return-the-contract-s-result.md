# i1412. An import must return the contract's result

Status: accepted

## Context

A plugin chooses the signature of each import, and the host links dynamic functions to whatever it declares. A function that answers by writing `results[0]` panics when the import has no result, and a panic on the kernel thread ends the process (CWE-248).

## Decision

- The linker refuses, when the plugin loads, a function import that does not return exactly one `result`, which every contract function returns.
- A host function never indexes its result slice (`val::answer`), and `orewyn::plugin::host` denies `clippy::indexing_slicing`.
- Parameters are not compared at load. A function answers a call with other arguments with an error, and a typed function is refused by Wasmtime.

## Consequences

A hostile signature is an ordinary load error: the instance does not start with it, and a reload keeps what runs. A contract function that returned something else than a `result` would need this rule changed; none does.
