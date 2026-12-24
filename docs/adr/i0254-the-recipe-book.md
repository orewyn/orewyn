# i0254. The recipe book

Status: accepted

## Context

A client's recipe book shows the recipes that the instance says are unlocked, and a click on one asks the instance to lay it out. The client knows each recipe only by a number and a description of its slots.

## Decision

- The book's recipes are read from the same data files as the recipes that craft. A recipe's number is its place in the order of the names. It is sent to clients and never saved: saves hold names.
- The book holds crafting, smelting, blasting and smoking recipes. Stonecutting, smithing and campfire recipes have no book on the client.
- Placing is done by the instance on a copy of the screen's slots, which are written only when the grid could be emptied. Which item fills which cell is a matching of cells to sorts of stacks, so no request makes it search for long.
- A click in the book raises `player/container-click` on the first input slot. A new event would change the contract of every plugin that guards containers, and those would not see it until they changed.
- Vanilla unlocks most recipes through advancements. Advancement rewards unlock them since issue 252; taking a crafted or cooked result unlocks the recipe too, as vanilla does.

## Consequences

The number of a recipe changes with the data version, which clients read anew at each join. A plugin sees that a player used the book, not which slots it took from. A stack with changed components is never taken for a recipe, except for the potion of a tipped arrow.
