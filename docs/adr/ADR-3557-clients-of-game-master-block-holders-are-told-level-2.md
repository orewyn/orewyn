# ADR-3557. A holder of the game master blocks is told level 2

## Context

The vanilla client opens the screens of command, structure, jigsaw and test blocks only from operator level 2. [ADR-3530](ADR-3530-the-rights-of-operators-are-permissions.md) made the blocks a permission and told the client the operator level alone, so a holder below level 2 saw no screen.

## Decision

- While a player has `orewyn:game-master-blocks`, its client is told the higher of its operator level and 2. Else it is told its own level.
- This replaces the last consequence of ADR-3530.
- Only the client is told. The commands, the rights and `operator-level` of the plugins keep the player's own level.

## Consequences

- The client also offers what else it gates on level 2, such as the game mode switcher. The instance still checks each request, and refuses what the player may not do.
