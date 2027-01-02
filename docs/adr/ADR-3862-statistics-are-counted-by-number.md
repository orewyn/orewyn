# ADR-3862. Statistics are counted by number

## Context

Counters of time change for every player on every tick. Kept by identifier, the first change after a published view copied a node of the tree with all its names ([ADR-0286](ADR-0286-statistics-travel-with-the-player-data.md)).

## Decision

A counter is found by its type and the registry ID of its key. The identifier stays in the player file, in what one instance sends to another or to the edge, and towards plugins. A key that no registry holds keeps its identifier. The registries are given to a player's counters when the player joins.

## Consequences

The file is read without the registries and rewritten byte for byte. Numbers never leave the process in saved or moved player data, so a game update renumbers nothing. Saving and listing counters sorts them by identifier.
