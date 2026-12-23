# 0144. The rename tables of the fixers are written by orewyn and committed

Status: accepted

## Context

[ADR 0012](0012-vanilla-data-not-committed.md) keeps Mojang data out of git. A fixer must know that `grass` became `short_grass`, and vanilla's data generator does not report renames.

## Decision

Each step holds its renames as a small constant in its own module, written by orewyn from the behaviour of the vanilla upgrade, and named after the DataVersion it belongs to. They are facts about a file format. No file of Mojang is copied.

## Consequences

The tables are checked against reference upgrades that are recorded locally and never committed. A rename that the references do not exercise is covered only by its unit test.
