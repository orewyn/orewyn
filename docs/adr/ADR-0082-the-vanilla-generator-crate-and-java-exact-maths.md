# ADR-0082. Vanilla maths is ported bit for bit from Java

## Context

What orewyn computes from vanilla world data must equal the vanilla server's result, and one different bit in a float can change a block.

## Decision

- The code is in `orewyn::vanilla::worldgen`. It does not depend on the protocol, the edge, the kernel or Wasmtime.
- It follows Java's rules and does not use platform maths: wrapping integers, no fused multiply-add, and a port of fdlibm where Java calls `StrictMath`. Integer narrowing casts that mirror Java are allowed, with a comment that says why.
- `Mth.sin` and `Mth.cos` are vanilla's table of 65,536 floats, built with fdlibm `sin`, with the entries 0, 16384, 32768 and 49152 set to exact values.
- A port is accepted when it matches, bit for bit, values that the vanilla server's own classes print. The Java programs and their output (numbers only, no Mojang data) are in `crates/orewyn/reference/`. They need Java 25.
- `orewyn::net::auth` keeps its own small `java.util.Random` and does not depend on the worldgen module.

## Consequences

Vanilla's Marsaglia gaussian calls `Math.log`, which HotSpot on x86-64 runs as an Intel routine. It can differ from `StrictMath.log` in the last bit. If a parity difference comes from a gaussian, port that routine.
