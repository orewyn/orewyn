# 0182. Criteria are indexed by subject, and players count what they listen for

Status: accepted

## Context

Vanilla registers every unfinished criterion as a listener per player and checks all listeners of a trigger on every event. A new player has about 1,900 `inventory_changed` criteria, nearly all for recipes.

## Decision

The catalogue files each criterion under the identifiers its condition requires of the trigger's subject (the changed item, the recipe, the killed type, the biome), found from the compiled condition. An event checks its subject's list and the list of criteria with no requirement; an event without the subject checks all, so that they are reported as undecided. The index is shared. A player holds a bit for each listening criterion and a count for each trigger, so an event that nobody listens for costs one comparison. A catalogue is immutable.

## Consequences

Dispatch cost grows with players and with the criteria that name the subject, not with the number of advancements. An inventory criterion with several item predicates is filed under all their items, so it is only checked when one of those changes. Plugins that add advancements need a new catalogue, and each player's `Progress` is made again from their saved file.
