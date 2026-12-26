# ADR-0273. Goals and brains run in the mob's own code

## Context

A third-party mob is a WebAssembly plugin. A native service for its AI would save little, because the plugin would still answer for each mob and goal across the boundary each tick.

## Decision

- The goal selector and the brain are one library, `orewyn_shared::ai`, with no I/O. A plugin's mobs run it in the plugin, and the native mobs run the same code natively.
- There is no host service for goals or brains. What needs the world, such as sensors and paths, is a host service that answers for many mobs in one call.
- The library is generic over the mob's context, memories and activities, so it names no mob.
- Its behaviour is held to vanilla's.

## Consequences

- A plugin's mob can have goals and behaviours of its own with no new contract.
- AI costs more in a plugin than natively.
- Each mob's selector and brain live in the plugin's memory, and a reload does not keep them unless the plugin saves what it needs.
- A change to the engine needs a new build of the plugins that use it.
