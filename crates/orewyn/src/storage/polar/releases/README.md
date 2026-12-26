<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# Files of the reference implementation

Each `vN.polar` holds format version N, written by a release of [Polar](https://github.com/hollow-cube/polar) from Maven Central, so the reader is tested against what the reference writes and not against our idea of it. Every file has one chunk: stone and grass in the lowest section, a desert biome cell, light, a chest block entity and, where the format has it, user data. They hold no Mojang data.

| File | `dev.hollowcube:polar` | Minestom build it ran on | Java |
|---|---|---|---|
| `v1.0.polar` | 1.0.0 | `dev.hollowcube:minestom-ce:5afce81de5` | 21 |
| `v1.polar` | 1.1.1 | `minestom-ce:5afce81de5` | 21 |
| `v2.polar` | 1.2.0 | `minestom-ce:8a5c610b7b` | 21 |
| `v3.polar` | 1.3.0 | `minestom-ce:7493b640b7` | 21 |
| `v4.polar` | 1.4.0 | `minestom-ce:1619cedc53` | 21 |
| `v5.polar` | 1.8.0 | `minestom-ce:1619cedc53` | 21 |
| `v6.polar` | 1.9.5 | `net.minestom:minestom-snapshots:ae7a80c59f` | 21 |
| `v7.polar` | 1.11.0 | `net.minestom:minestom-snapshots:ae7a80c59f` | 21 |
| `v8.polar` | 1.17.1 | `net.minestom:minestom:2026.12.07b-26.3` | 25 |

The Minestom build matters: it writes the NBT, and versions up to 3 need the named form of older builds.

To write one again, compile `Gen.java`, then run `java -cp <polar, Minestom and its dependencies>:. Gen vN.polar N <data version>`, with 0 as the data version before version 6, 3839 for 6 and 3953 for 7. Version 8 takes the data version of its Minestom build. The `v1.0.polar` run passes 0 as N.
