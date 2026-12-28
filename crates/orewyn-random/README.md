<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-random

Purpose: the one place for the random sources that must match Java bit for bit: the 48-bit generator of `java.util.Random` and `LegacyRandomSource`, Xoroshiro128++ and `WorldgenRandom`, each with its positional factory ([ADR-0810](../../docs/adr/ADR-0810-java-random-sources-are-one-crate.md)).

Public API: `RandomSource` and `PositionalFactory`, with `LegacyRandom`, `XoroshiroRandom`, `WorldgenRandom`, `WorldRandom` and their factories; `get_seed` (`Mth.getSeed`), `java_string_hash` and `seed_from_text`; `log`, fdlibm's `__ieee754_log`, which is what `StrictMath.log` runs; `java`, the number conversions that the draws need.

`orewyn-behaviour` re-exports it as `worldgen::random`, so `orewyn::vanilla::worldgen::random` names it too.

Known gap: gaussians use fdlibm `log`, while vanilla calls `Math.log` (an Intel libm routine on x86-64), so a gaussian can differ in its last bit. No terrain step draws one.

Must not depend on: any other orewyn crate.
