# 0672. Plugins read whether the instance is in offline mode

Status: accepted

## Context

A plugin may offer a tool only where players join without an account, such as a screenshot tool for development (issue #311). No host contract told it. `host:settings/read` reads the plugin's own folder, and a new field in the entry point or a new function of an existing contract would change a version that built plugins import.

## Decision

- A new host contract `host:instance/read@0.1.0`, permission `host:instance/read`, holds facts that the instance's config sets. Its first function is `offline-mode -> bool`; decide may call it.
- It is true when `online-mode = false` and `forwarding.mode = "none"`. Behind a proxy it is false: the proxy checks the players, and the instance cannot see how.
- The SDK offers `ctx.offline_mode()`, which is false when the call fails.

## Consequences

Built plugins keep working. A later fact about the instance is a function of this contract. A plugin learns a security fact about the instance, so it needs a permission that the admin approves.
