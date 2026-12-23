# 0310. The parity check replays vanilla's decoration order

Status: accepted

## Context

A feature that crosses a chunk border sees what its neighbours have already written, so vanilla's blocks near a border depend on the order in which it decorated the chunks. The recorder ran each set in two load orders and the features check skipped every chunk that differed: 334 of 3,264 overworld chunks and 1,406 of 3,264 Nether chunks were compared. A chunk that both runs happened to agree on could still differ under Loam's order, so the differences left over mixed real faults with order.

The 26.4.1 server decorates inside `ChunkStatusTasks.generateFeatures`, which calls `ChunkGenerator.applyBiomeDecoration` and returns only when it is done. The tasks run one after another, so one run has a total order.

## Decision

- A Java agent (`xtask/java/DecorationOrderAgent.java`) wraps `applyBiomeDecoration` while the recorder runs the server, and writes `order.txt` next to the manifest. It uses `java.lang.classfile` of JDK 25, so it needs no library. It writes a line `overlap` when two decorations run at once, and the recorder then fails, as it does when a chunk is decorated twice.
- The recorder freezes ticks (`tick freeze`) before it loads chunks, so block and fluid ticks do not change the reference after generation.
- Parity means: given the order that vanilla used, Loam writes the same blocks in every chunk. The features check decorates in the recorded order and compares each target once nothing can write into it any more. No chunk is skipped for its load order. The replay runs only the decorations that a compared chunk depends on.
- `LOAM_PARITY_REQUIRE=1`, which the full `cargo xtask check` sets on its tests and `cargo xtask parity --quick` sets, makes a missing recording a failure that names the command. `cargo test` without it skips and says so.
- The served world is free to use another legal order; that is not part of this decision.

## Consequences

- The differences that the check reports are differences in what Loam places, not in when. `tests/it/features_parity/baseline.txt` now lists them for each dimension until [ADR 0212](0212-features-parity-is-a-ratchet.md) is retired.
- A recording made before the agent has no `order.txt` and must be made again.
- A machine that runs the full check needs the `terrain` and `features` recordings of all three dimensions. `--quick` records the small sample in a few minutes.
- The terrain and light checks still skip `order_dependent` chunks: the light check reads stored light, which this does not replay.
