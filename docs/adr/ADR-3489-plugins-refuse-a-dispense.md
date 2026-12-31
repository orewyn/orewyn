# ADR-3489. A plugin can refuse a dispense

## Context

A `dispense` claim answered a cost or nothing ([ADR-2748](ADR-2748-plugins-say-what-a-dispenser-does-to-a-block.md)). With nothing, the core may throw the item out, so the core had to know that a full respawn anchor keeps a dispenser's glowstone.

## Decision

The hook answers `used(cost)`, `refused` or nothing. After `refused` the dispense fails and the dispenser keeps the item. The SDK type is `orewyn::blocks::Dispense`. The core has no behaviour for glowstone.

## Consequences

- A `#[orewyn::dispensed]` handler returns `Option<Dispense>`: `Some(cost)` becomes `Some(Dispense::Used(cost))`.
- Without a plugin that claims the anchor, a dispenser throws glowstone out at a full anchor too.
