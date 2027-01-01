# ADR-3561. The config version stays 0 before release

## Context

[ADR-0308](ADR-0308-version-the-config-schema.md) raises the config version with each breaking change. Before 1.0 the schema is not promised, and a version count and its upgrade warning ask admins to follow changes of a draft.

## Decision

- The config version is 0 until Orewyn 1.0. A key that is renamed, removed or changed before then raises nothing.
- A file with version 1, 2 or 3, which earlier builds wrote, is read as version 0. A higher number is refused by its number, before any key is read.
- The replaced keys `worlds.job-share` and `enforce-secure-chat` are still read, in any file.
- An instance does not warn about the version and never writes the file.

## Consequences

A change to the schema before 1.0 can stop an instance that has an older file. The first raise after 1.0 must decide what a file that says 1, 2 or 3 means, and brings the upgrade of ADR-0308 back.
