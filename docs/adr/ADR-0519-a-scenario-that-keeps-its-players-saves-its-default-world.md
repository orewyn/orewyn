# ADR-0519. A scenario that keeps its players saves its default world

## Context

An instance keeps players in the save folder of its default world ([ADR-0152](ADR-0152-player-data-in-the-vanilla-format.md)), and harness worlds have no `storage`, so calls about a player's values are refused. A player store only for tests is rejected.

## Decision

`Scenario::keep_players` gives the default world of the run `storage = "vanilla:anvil"` and a `path` in a temporary folder, beside the plugin folder of the run. The harness removes the folder before each run of the scenario and when the scenario ends.

## Consequences

The default world of such a run also saves its chunks. A replay of the run finds no folder and starts with players who were never there.
