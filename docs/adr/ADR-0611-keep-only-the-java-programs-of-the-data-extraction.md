# ADR-0611. Keep only the Java programs that the data extraction needs

## Context

orewyn is public. Java programs that record test data from vanilla, drive the real client or run the Slime tool, and text files with values that such programs print, do not belong in a public repository.

## Decision

- `crates/orewyn/java/` holds only the eight programs that `cargo xtask extract-data` runs: `BehaviourReport`, `BlockEntityReport`, `BlockReport`, `CollisionReport`, `LightOracle`, `LightReport`, `PathReport` and `SpawnReport`.
- There is no `crates/orewyn/reference/`, and no test that only compares with such files.
- There is no task that only runs another Java program: no `*-record` task of such a program, no `components-record`, `client-check`, `screenshot` or `slime-tool`, and no test of `slime:storage` against the Slime tool.
- The reference chunk recorder stays. It does not write the order in which vanilla decorated the chunks.
- The committed JSON recordings stay, and the tests replay them.

This replaces [ADR-0223](ADR-0223-the-client-check-drives-the-real-client.md) and [ADR-0311](ADR-0311-screenshots-of-a-running-instance.md). Where another record names a removed program or task, this one holds.

## Consequences

- A new or changed case of a recorded test cannot be recorded, and a new Minecraft version cannot be recorded again, without a new recorder.
- Nothing checks orewyn with the real client, or its Slime files with another tool.
- The noise, carved features, end features, `HashSet` order, loot drops and enchanting offers are not compared with vanilla.
- A features comparison over reference chunks cannot replay vanilla's decoration order.
