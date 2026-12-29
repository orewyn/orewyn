# ADR-0341. Packages compile at the same time

## Context

A start and a reload compiled one package after another. Parallel compilation of one package ([ADR-2780](ADR-2780-packages-compile-on-a-pool-of-their-own.md)) leaves cores idle with many small packages. Wasmtime counts the hits of its cache, but does not say for which component, and the log says it for each package.

## Decision

- All packages that a start or a reload needs compile at the same time, on the same pool.
- The log lines follow in the order and at the places of before.
- When some packages of one batch came from the cache and some did not, a mark tells them apart: an empty file in `plugins.cache-dir/seen` for each package that was compiled with the settings of this engine. The mark only chooses the log line. No code is read from it.

## Consequences

The memory of a start grows with the number of packages that compile at once, at most one for each core. A mark stays when Wasmtime removes an old entry, so that in a mixed batch the log can name a package as loaded that was compiled again.
