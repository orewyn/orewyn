# ADR-0173. Item facts and recipes are read from the data at start

## Context

Stack limits, tools, fuel and recipes differ by item, and vanilla ships them as data.

## Decision

- The instance reads `reports/items/*.json`, the item and block tags and `data/minecraft/recipe` into the tables of its model.
- Two facts are not in the extracted data and are written in the code: the burn times of the `cooking/time_*` providers, and what a used bucket or bottle leaves behind.

## Consequences

A new item or recipe needs no code, except a new burn time class.
