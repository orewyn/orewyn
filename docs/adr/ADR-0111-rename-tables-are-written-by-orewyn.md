# ADR-0111. The fixers' rename tables are written by orewyn and committed

## Context

A fixer must know the renames, vanilla's data generator does not report them, and Mojang data stays out of git ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).

## Decision

Each step holds its renames as a small constant in its own module, named after its DataVersion. orewyn writes it from the behaviour of the vanilla upgrade. These are facts about a file format, and no Mojang file is copied.

## Consequences

The tables are checked against reference upgrades recorded locally and never committed. A rename that no reference exercises is covered only by its unit test.
