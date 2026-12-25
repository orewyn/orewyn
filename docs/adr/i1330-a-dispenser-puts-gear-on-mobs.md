# i1330. The saddle and body of a mob are two more slots of its gear

Status: accepted

## Context

A dispenser saddles and dresses animals. [ADR i1273](i1273-the-gear-of-a-mob.md) left the `saddle` and `body` slots in the NBT until mobs wear them. They have to be shown, saved and dropped like the other six.

## Decision

The typed gear of a mob has eight slots: `body` and `saddle` join the six. Which mob takes which item from a dispenser is a table in code, held to the item report of the vanilla data by a test. The chest of a donkey, mule or llama stays `ChestedHorse` in its NBT until it has slots to hold items.

## Consequences

Showing, saving, dropping and `summon` work for saddles and body armour without code of their own. Players have no such slot, so their equipment code answers nothing for them. Body armour protects nothing yet.
