# ADR-2731. The vanilla audit holds the entity table

## Context

[ADR-0167](ADR-0167-entity-and-poi-files-and-the-coverage-table.md) gave every entity type a line with the milestone that builds it, in `orewyn-anvil`. The milestone numbers are old and say nothing about what is built.

## Decision

The vanilla audit replaces that table and its test. `entity-bodies.txt` has a row for each entity type of the registry. `mob-minds.txt` has a row for each living entity of `reports/spawn.json` except `armor_stand` and `mannequin`, because a mob's body is Orewyn's and its mind is Fallow's. The module `orewyn_anvil::coverage` is removed with its one user.

## Consequences

A new entity type of the game fails the audit test until it has a row. The test is in `xtask`, so `orewyn-anvil` alone no longer checks it.
