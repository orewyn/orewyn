# i0205. Goals and brains run in the mob's own code

Status: accepted

## Context

A third-party mob is a WebAssembly extension ([ADR 0670](0670-the-vanilla-mobs-are-a-native-module.md)); the vanilla mobs are native. The [mob AI milestone](../milestones/mob-ai.md) prompt asked to measure, before writing the AI, whether a plugin's goals should run in its WebAssembly or in a native service that asks the plugin only for decisions.

`cargo bench -p orewyn --bench ai` ticks the same herd of 10,000 mobs natively and inside the test plugin `test:ai`: six goals a mob, or a brain with a sensor, three activities and six behaviours. On a shared 4-core machine:

| 10,000 mobs | Native, ns for a mob and tick | WebAssembly, ns for a mob and tick | Memory of the plugin |
|---|---|---|---|
| Goals | 39 | 136 | 4.2 MiB |
| Brains | 119 | 348 | 15.9 MiB |

The WebAssembly time is what the kernel thread is busy for one call that ticks the herd. A mob tick is budgeted at about 5 µs ([performance](../design/performance.md)).

A native service could save at most the difference, under 0.1 µs a mob for goals and 0.25 µs for brains. It would spend part of it again: the plugin must still say for each mob and goal whether it can start or go on, so those answers, and every start, tick and stop, cross the boundary each tick.

## Decision

- The goal selector and the brain are one library, `orewyn_shared::ai`, with no I/O. A plugin's mobs run it in the plugin, and the native mobs run the same code natively.
- There is no host service for goals or brains. What needs the world, such as sensors and paths, is a host service that answers for many mobs in one call.
- The library is generic over the mob's context, memories and activities, so it names no mob.
- Its behaviour is held to vanilla's by recorded cases (`cargo xtask ai-record`).

## Consequences

- A plugin's mob can have goals and behaviours of its own with no new contract.
- AI costs about three times as much in a plugin as natively, about 7% of the budget of a mob at most in this measurement. Real goals do more work than these.
- Each mob's selector and brain live in the plugin's memory, about 0.4 to 1.6 KiB a mob here, and a reload does not keep them unless the plugin saves what it needs.
- One call for 10,000 brains takes about 3.5 ms, close to the soft deadline of 5 ms. Mobs of several regions are ticked by several copies.
- A change to the engine needs a new build of the plugins that use it.
