# ADR-0235. No example server configurations

## Context

Example configurations with a README each must be kept in step with the config.

## Decision

The repository holds no example configurations. Admins start from the file that the first start writes, the configure guide and the config reference. The configurations in `crates/orewyn/tests/configs/` are test fixtures, and a test starts each one.
