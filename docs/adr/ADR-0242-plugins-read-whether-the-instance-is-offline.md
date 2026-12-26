# ADR-0242. Plugins read whether the instance is in offline mode

## Context

A plugin may offer a tool only where players join without an account. A new field in the entry point or a new function of an existing contract would change a version that built plugins import.

## Decision

- The host contract `host:instance/read@0.1.0`, permission `host:instance/read`, holds facts that the instance's config sets. `offline-mode -> bool` is one, and decide may call it.
- It is true when `online-mode = false` and `forwarding.mode = "none"`. Behind a proxy it is false: the proxy checks the players, and the instance cannot see how.
- The SDK offers `ctx.offline_mode()`, which is false when the call fails.

## Consequences

A plugin learns a security fact about the instance, so it needs a permission that the admin approves. A later fact about the instance is a function of this contract.
