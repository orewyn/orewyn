# ADR-0479. Lighting, world upgrade and service storage are not plugin contracts

## Context

The instance can bind no plugin as lighting, world upgrade or service storage. The lighting shape also does not fit: it lights a whole chunk and lacks the updates after block changes. A contract frozen unused would promise a shape that no plugin has tried.

## Decision

- There is no `orewyn:lighting/api`, `orewyn:world-upgrade/api` or `orewyn:service-storage/api` in the WIT.
- The typed traits `Lighting`, `WorldUpgrader` and `ServiceStorage` are internal interfaces of the built-in providers. The SDK does not offer them, and they may change after the stable release.
- A contract can come in a minor version, together with the code that binds a plugin to it and a test plugin that provides it. Every new engine contract follows this rule.

## Consequences

A world is lit by `vanilla:lighting` or has full sky light, old worlds are upgraded by `vanilla:upgrade`, and a service instance stores its data with `sqlite:storage`.
