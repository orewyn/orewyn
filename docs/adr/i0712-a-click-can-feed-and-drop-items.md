# i0712. A click on a block can feed the player and drop items

Status: accepted

## Context

A cake is eaten by clicking it, a full composter gives bone meal, and hoppers and droppers put items into composters. A block provider knows nothing of players, hunger or item entities.

## Decision

`BlockUse` says whether the player can eat (`hungry`) and `ItemFacts` how likely the held item composts (`compost`). `Reaction` names the food that the player eats (`eats`) and the items that drop above a position (`spills`); only a click applies them. A hopper or dropper asks the composter's provider about the same click, so the rules of the layers exist once. The chance of each compost tier is in the item table, taken from the name in the `minecraft:compostable` component.

## Consequences

Only native providers have these fields, as the block behaviour trait is not in WIT. A data pack that changes the values of a compost tier has no effect until the providers of the tiers are extracted.
