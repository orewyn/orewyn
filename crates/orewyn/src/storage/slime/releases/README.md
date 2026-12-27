<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# Slime maps of older tools

Each `vN.slime` holds format version N, written by code of its time, so the reader is tested against what the tools wrote. Each was made from a vanilla world with `setblock` and `summon`: a stone, a gold block at y -60, a copper block, a chest with five diamonds, stairs, a pig and an armour stand. They hold no Mojang data.

| File | Writer | Minecraft of the world |
|---|---|---|
| `v9.slime` | The serialiser of SlimeWorldManager for 1.18.2 (InfernalSuite/AdvancedSlimePaper commit `9f7de8cb`), without its server | 1.18.2, default flat preset |
| `v10.slime` | The importer of the AdvancedSlimePaper build for 1.20.2 of 1 November 2023 | 1.20.2, void |
| `v11.slime` | The importer of the AdvancedSlimePaper build for 1.20.2 of 10 December 2023 | 1.20.2, void |

The files are committed test data. orewyn has no program that writes them again.
