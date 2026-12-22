# 0244. Item facts and recipes are read from the data at start

Status: accepted

## Context

Stack limits, tools, fuel and recipes differ by item, and vanilla ships them as data.

## Decision

- `loam-server` reads `reports/items/*.json`, the item and block tags and `data/minecraft/recipe` into the tables of `loam-model`.
- Two facts are not in the extracted data and are written in the code: the burn times of the `cooking/time_*` providers, and what a used bucket or bottle leaves behind.
- Recipe types: shaped, shapeless, smelting, blasting and smoking.

## Consequences

A new item or recipe of a new version needs no code, except a new burn time class. Extending `extract-data` can remove the burn time table. Dyeing that keeps components, the special recipes, campfire cooking, stonecutting and smithing are not done.
