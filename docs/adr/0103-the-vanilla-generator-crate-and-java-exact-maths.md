# 0103. The vanilla generator crate and Java-exact maths

Status: accepted

## Context

The overworld milestone needs `vanilla:overworld` to give the same blocks as the vanilla server for the same seed ([parity](../design/parity.md), Tier 1). Terrain is a chain of floating point maths: one different bit in a noise value can flip a block. The vanilla server is Java, so its results follow Java's rules: wrapping integers, no fused multiply-add, and `StrictMath` (fdlibm) or HotSpot intrinsics for `log`, `sin` and the like.

Track B of the overworld milestone builds the maths in a new crate. The milestone prompt names it `orewyn-vanilla-gen`. Adding a crate changes the workspace layout, which the milestone prompt already lists and approves.

## Decision

- New crate `crates/orewyn/src/vanilla`, native, with no dependency on `orewyn-protocol`, `orewyn-edge`, the kernel or Wasmtime. The layering check enforces that.
- The crate copies Java's behaviour and does not use platform maths. Integer narrowing casts that mirror Java are allowed crate-wide with a comment saying why. Where Java calls `StrictMath`, the crate ports fdlibm (`math::log` is `__ieee754_log`).
- Every step is tested against values that the vanilla server's own classes print. `crates/orewyn/reference/` holds the small Java programs that produce them and their output (numbers only, no Mojang data). They run on the unobfuscated server jar that `cargo xtask extract-data` caches in `.cache/`, with Java 25.
- `java.util.Random` is implemented here (`random::JavaRandom`). The copy in `orewyn-auth` stays, because `orewyn-auth` should not depend on the generator crate. Extract a shared crate at the third copy.

## Consequences

- A port of a Java routine is accepted when it matches the reference output bit for bit on recorded inputs.
- Known gap: vanilla's Marsaglia gaussian calls `Math.log`, which HotSpot on x86-64 runs as an Intel libm routine. It differs from `StrictMath.log` in the last bit for about 7 in 100 inputs. Terrain does not draw gaussians. If a feature step that does shows a parity difference, port the Intel routine.
- `orewyn-auth` keeps its own small `java.util.Random` until a third user exists.
