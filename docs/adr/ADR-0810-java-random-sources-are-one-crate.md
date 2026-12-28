# ADR-0810. The Java random sources are one crate

## Context

The kernel and the network layer each had a copy of `java.util.Random`, beside the random sources of `orewyn-behaviour`, which neither may depend on. [ADR-0693](ADR-0693-a-crate-for-each-concern.md) gives a concern that others build on a crate of its own.

## Decision

- `orewyn-random` holds the random sources that match Java bit for bit, with what their draws need: fdlibm's `log` and Java's number conversions. It depends on no orewyn crate.
- `java.util.Random` is its `LegacyRandom`, which the kernel and the network layer use in place of their copies.
- `orewyn-behaviour` re-exports it as `worldgen::random`, so its callers keep their paths.

## Consequences

- The network layer compiles the other random sources and MD5, which it does not call.
- `log` and the conversions live in a crate that is named for random numbers, because the gaussian draws need them and `orewyn-behaviour` cannot be below its users.
