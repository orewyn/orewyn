# ADR-0740. The scoreboard is saved in vanilla's `scoreboard.dat`

## Context

The scoreboard of the instance ([ADR-0719](ADR-0719-the-instance-keeps-the-scoreboard.md)) has to outlast a restart, and a save that comes from vanilla has one already, with teams and fields that orewyn does not use.

## Decision

- The scoreboard is read at the start from `data/minecraft/scoreboard.dat` of the default world, and written there when it changed: with the periodic save, a save on request and the stop.
- The teams, the criteria, number formats and display names of scores stay as the file holds them. A title stays as the file holds it until a plugin changes it.
- A criterion other than `trigger` is kept, and orewyn does not count it.
- A file that cannot be read, or holds more than the scoreboard takes, refuses the start.

## Consequences

- An instance whose default world has no folder keeps the scoreboard in memory. A read-only world gives its scoreboard and keeps no change.
- A replay reads the scoreboard of the save and writes none.
