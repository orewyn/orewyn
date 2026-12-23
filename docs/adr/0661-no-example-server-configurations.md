# 0661. No example server configurations

Status: accepted

## Context

`examples/` held five server configurations with a README each, for admins to copy ([ADR 0217](0217-example-configurations.md)). The owner asked for them to go.

## Decision

Delete `examples/`. Admins start from the file that the first start writes, the [configure guide](../guides/configure.md) and the [config reference](../reference/config.md). The five configurations stay as test fixtures in `crates/orewyn/tests/configs/`, and `crates/orewyn/tests/it/configs.rs` starts each one.

## Consequences

A change that breaks one of these setups still fails a test. There is no ready-made file to copy, and nothing to keep in step with a README. This supersedes ADR 0217.
