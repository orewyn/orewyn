# i1801. Keep only the Java programs that the data extraction needs

Status: accepted

## Context

orewyn is to be public. The repository held Java programs that recorded test data from vanilla, drove the real client and ran the Slime tool, and text files with values that they printed, such as the drops of every loot table. The owner asked for the repository to hold no `.java` files and no such files.

## Decision

- `crates/orewyn/java/` keeps only the eight programs that `cargo xtask extract-data` runs: `BehaviourReport`, `BlockEntityReport`, `BlockReport`, `CollisionReport`, `LightOracle`, `LightReport`, `PathReport` and `SpawnReport`.
- `crates/orewyn/reference/` is removed, with the tests that only compared with its files.
- The tasks that only ran a removed program are removed: the `*-record` tasks of those programs, `components-record`, `client-check`, `screenshot` and `slime-tool`. So are the tests of `slime:storage` against the Slime tool.
- The reference chunk recorder stays. It no longer writes `order.txt`, the order in which vanilla decorated the chunks.
- The committed JSON recordings stay, and the tests that replay them.

This supersedes [ADR 0600](0600-the-client-check-drives-the-real-client.md) and [ADR i0312](i0312-screenshots-of-a-running-instance.md). Where an older ADR names a removed program or task, it says how things were.

## Consequences

- A new or changed case of a recorded test cannot be recorded, and a new Minecraft version cannot be recorded again. A recorder would have to be written first.
- Nothing checks orewyn with the real client, or its Slime files with another tool.
- The noise, carved features, end features, `HashSet` order, loot drops and enchanting offers are no longer compared with vanilla.
- A features comparison over reference chunks cannot replay vanilla's decoration order ([ADR 0310](0310-parity-replays-vanillas-decoration-order.md)).
