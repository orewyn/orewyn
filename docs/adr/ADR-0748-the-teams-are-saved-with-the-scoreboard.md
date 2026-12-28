# ADR-0748. The teams are saved with the scoreboard, in vanilla's `scoreboard.dat`

## Context

[ADR-0742](ADR-0742-the-instance-keeps-the-teams.md) keeps the teams of the instance in memory. [ADR-0740](ADR-0740-the-scoreboard-is-saved-in-vanilla-s-file.md) saves the rest of the scoreboard in the file in which vanilla also keeps its teams.

## Decision

- The teams and their members are read from `Teams` in `scoreboard.dat` and written there, at the same times as the rest of the scoreboard.
- What orewyn does not use of a team, such as `DeathMessageVisibility`, stays as the file holds it. So does a title, prefix, suffix or colour until it changes.
- A team or member name that the teams do not take refuses the start.

## Consequences

- A team that a plugin set stays after the plugin is gone, as its objectives do.
- The members of a team include entities that are not loaded.
