# i1283. Villager offers stay in the entity NBT

Status: accepted

## Context

A villager keeps a level, experience and a list of offers, each with its uses and demand. Vanilla saves them in `VillagerData`, `Xp` and `Offers` of the entity. orewyn already keeps the whole NBT of an entity from a save, a summon or a spawn egg, and writes it back.

## Decision

The kernel holds no copy. It reads the trade of a villager from the kept NBT when a screen needs it, and writes it back after offers are drawn or taken (`TradeFormat`). The trade sets of the data (`trade_set`, `villager_trade` and their tags) are read once into `ItemData`. A villager draws its offers when a player first asks for them, as in vanilla. The draws are orewyn's own, not vanilla's random sequences.

## Consequences

A vanilla world's villagers show their offers, and no field of the entity or new save code is needed. Each look at a screen decodes the NBT of one villager, which happens at the pace of a player's clicks. What changes offers without a player, such as restocking, writes the same NBT.
