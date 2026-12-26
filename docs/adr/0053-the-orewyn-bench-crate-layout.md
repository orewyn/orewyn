# 0053. The orewyn-bench crate layout

Status: accepted (the owner approved the layout on 2026-12-20)

## Context

The benchmark tool milestone adds a benchmark tool: simulated players that drive a real instance over the real protocol, scripted behaviours, growth-curve fits and a regression gate. The tool must not learn Java packet types, so that [ADR 0006](0006-one-protocol-variant-behind-the-edge.md) holds.

## Decision

- `crates/orewyn/src/tools/bench` is a library and a binary. It holds scenarios, behaviours, the swarm, measurement, curve fits, the gate and reports.
- `orewyn-bench` depends directly on `orewyn-testclient`, and on the neutral crates `orewyn-model` (the stable hash) and `orewyn-plugin` (packaging test plugins). It must not depend on `orewyn-protocol`, `orewyn-edge`, `orewyn-kernel`, `orewyn-host` or `orewyn`. `cargo xtask check` proves the direct dependencies; `orewyn-testclient` carries the packet types and offers neutral methods (join, leave, ping, move, send a named packet, codec check).
- `bench/scenarios/*.toml` holds one file for each scenario, `bench/behaviours/*.toml` one for each behaviour, `bench/instances/` the instance configs, and `bench/curves.toml` the expected growth class of each scenario and metric. All of it is committed and reviewed like code.
- Measured numbers depend on the machine, so they are not committed: they go to `target/orewyn-bench/` ([ADR 0057](0057-baselines-on-the-machine.md)).
- Tests of the kernel and the server use the swarm through `orewyn-bench` as a dev-dependency of `orewyn`.

## Consequences

The tool has one place to grow: later milestones add scenarios, behaviours and steps. The dependency check has one more rule: the protocol is reachable from `orewyn-bench` only through `orewyn-testclient`.
