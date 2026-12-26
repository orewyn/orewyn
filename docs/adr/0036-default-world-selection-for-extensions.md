# 0036. An extension with no `worlds` list runs in the default world

Status: superseded by [ADR i1707](i1707-plugins-run-on-the-whole-instance.md)

## Context

The design says that a foundation is enabled in all worlds and an extension only in the worlds that the admin selects. A config of the instance plugins milestone has no `worlds` key, and its extensions must keep working. Open question 1 of the world plugins prompt offers the other choice: refuse to start until each extension names its worlds.

## Decision

- A foundation with no `worlds` list runs in every world, including temporary worlds.
- An extension with no `worlds` list runs in the default world only, and the log says so once at start.
- A `worlds` list applies at every scope. An entry is a world ID, or a prefix that ends with `*`. An entry with no `*` that names no persistent world stops the start.
- A child plugin ID inherits `scope` and `worlds` from its parent, and its own setting wins, as with toggles.

## Consequences

Configs from the instance plugins milestone keep their behaviour. An admin who adds worlds must list them for each extension, and the log line tells them why a plugin is quiet in another world.
