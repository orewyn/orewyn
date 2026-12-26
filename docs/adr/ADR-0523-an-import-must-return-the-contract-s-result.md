# ADR-0523. An import must return the contract's result

## Context

A plugin chooses the signature of each import. A host function that writes a result the import does not have panics, and a panic on the kernel thread ends the process.

## Decision

- The linker refuses, when the plugin loads, a function import that does not return exactly one `result`, which every contract function returns.
- A host function never indexes its result slice (`val::answer`), and `orewyn::plugin::host` denies `clippy::indexing_slicing`.
- Parameters are not compared at load. A function answers a call with other arguments with an error, and Wasmtime refuses a typed function.

## Consequences

A hostile signature is an ordinary load error. A contract function that returns something else than a `result` would need this rule changed.
