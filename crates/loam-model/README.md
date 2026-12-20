# loam-model

Purpose: neutral types that the edge and the kernel share, so the edge never hands a Java type to the rest of the instance. Text components, the status request and decision, the player profile, the connection facts, and the bounded channels between the edge and the kernel.

Public API: `Text`, `StatusView`, `StatusRequest`, `StatusDecision`, `PlayerProfile`, `ConnectionInfo`, `check_png_64x64`, `edge_channel`, `EdgeLink`, `EdgeEvents`.

Must not depend on: `loam-protocol`, Wasmtime.
