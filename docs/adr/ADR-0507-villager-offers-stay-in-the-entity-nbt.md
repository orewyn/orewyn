# ADR-0507. Villager offers stay in the entity NBT

## Context

Vanilla saves a villager's level, experience and offers in `VillagerData`, `Xp` and `Offers`, and orewyn already keeps an entity's NBT and writes it back.

## Decision

- The kernel holds no copy. It reads a villager's trade from the NBT when a screen needs it, and writes it back after offers are drawn or taken (`TradeFormat`). Whatever else changes offers writes the same NBT.
- The trade sets of the data (`trade_set`, `villager_trade` and their tags) are read once into `ItemData`.
- A villager draws its offers when a player first asks for them, as in vanilla. The draws are not vanilla's random sequences.
