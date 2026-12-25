# i1381. A scenario that keeps its players saves its default world

Status: accepted

## Context

An instance keeps its players in the save folder of its default world ([ADR 0201](0201-player-data-in-the-vanilla-format.md)). The worlds of a harness run have no `storage`, so every call about a player's values is refused, and a plugin author cannot test what a plugin stores on a player.

## Decision

`Scenario::keep_players` gives the default world of the run `storage = "vanilla:anvil"` and a `path` in a temporary folder, which is what an admin's instance has. The harness removes the folder before each run of the scenario, so the runs that it compares start alike, and again when the scenario ends. The folder is beside the plugin folder of the run, never in it.

A player store in memory was the other choice. It would be a second store that only tests use, and the test would not show what an instance does.

## Consequences

A plugin test sees the same store, limits and refusals as an instance. The default world of such a run also saves its chunks. A replay of such a run finds no folder and starts with players who were never there, as the run did. A scenario that does not ask runs as before.
