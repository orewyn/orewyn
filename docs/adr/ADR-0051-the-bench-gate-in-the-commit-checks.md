# ADR-0051. Define the verdict of the bench gate

## Context

The gate runs short windows on shared machines, so its verdict must tolerate noise and reject runs that measured nothing.

## Decision

`cargo xtask bench --gate` uses `gate-sizes` and short runs.

- It fails on a curve above its expected class in two of three fits, on a counter unit cost over its margin, on a time or memory unit cost over its margin against the machine's baseline, and on a packet that does not decode or re-encode to the same bytes.
- An "unclear" exponent votes for the lower class. A first run that finds a curve above its class repeats three times, and the majority decides.
- A run is invalid, neither pass nor fail, when the swarm is the bottleneck or the instance trapped a plugin.
- A run keeps no plugin cache.

## Consequences

A change of `bench/curves.toml` is what accepts a worse curve.
