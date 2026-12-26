# ADR-0511. The saddle and body of a mob are two more slots of its gear

## Context

A dispenser saddles and dresses animals, and saddles and body armour must be shown, saved and dropped like other gear.

## Decision

- The typed gear of a mob ([ADR-0504](ADR-0504-the-gear-of-a-mob.md)) has eight slots, `body` and `saddle` among them. Players have no such slots.
- Which mob takes which item from a dispenser is a table in code, held to the item report of the vanilla data by a test.
- The chest of a donkey, mule or llama is `ChestedHorse` in its NBT and holds no items.

## Consequences

Body armour protects nothing.
