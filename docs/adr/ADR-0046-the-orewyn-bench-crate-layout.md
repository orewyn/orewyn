# ADR-0046. The benchmark tool sees only the test client

## Context

The benchmark tool drives a real instance over the real protocol and must not learn Java packet types ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)).

## Decision

- `orewyn::tools::bench` observes through the neutral methods of the test client (join, leave, ping, move, send a named packet, codec check) and does not reach the protocol, the edge, the kernel, the host or the instance. `cargo xtask check` enforces it.
- Its inputs are committed and reviewed like code: one file for each scenario in `bench/scenarios/` and for each behaviour in `bench/behaviours/`, instance configs in `bench/instances/`, and expected growth classes in `bench/curves.toml`.
- Measured numbers are not committed; they go to `target/orewyn-bench/` ([ADR-0050](ADR-0050-baselines-on-the-machine.md)).
