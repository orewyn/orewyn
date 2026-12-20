# loam-model

Purpose: neutral types that the edge and the kernel share, so the edge never hands a Java type to the rest of the instance. Text components, the status request and response, the player profile, and the bounded channel between the edge and the kernel.

Public API: `Text`, `StatusDefaults`, `StatusDecision`, `PlayerProfile`, `EdgeEvent`, `EdgeLink`.

Must not depend on: `loam-protocol`, Wasmtime.
