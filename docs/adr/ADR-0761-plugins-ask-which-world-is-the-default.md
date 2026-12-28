# ADR-0761. Plugins ask which world is the default one

## Context

A plugin that keeps something on one world for the whole instance, such as fallow's `/bossbar`, had to ask the admin to repeat `[worlds] default` in its own settings.

## Decision

`host:worlds/read.default-world` gives the ID of the default world, and the SDK has `ctx.default_world()`. It returns an ID, as `all` does, and `ctx.world(&id)` gives the handle.

## Consequences

A plugin makes two calls to get a handle. The value comes from the config and does not change while the instance runs.
