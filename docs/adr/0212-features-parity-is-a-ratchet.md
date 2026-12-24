# 0212. The features parity check is a ratchet until features are complete

Status: superseded by [0321](0321-features-parity-allows-no-difference.md). [ADR 0310](0310-parity-replays-vanillas-decoration-order.md) replays vanilla's decoration order, so the counts no longer include load order; `baseline.txt` now starts each line with the dimension, and the Nether and the End allow no difference.

## Context

`features_parity` asserted that no block differs from the recorded vanilla chunks. Features are not complete (trees are still being ported, and load order changes blocks that the recorder does not flag), so `cargo xtask check` failed on every machine with a features recording.

## Decision

`crates/orewyn/tests/storage/features_parity/baseline.txt` records how many blocks differ in each chunk. A chunk fails when it differs by more than that count plus a tenth of it plus 64 blocks; a chunk that is not listed is allowed 64. `OREWYN_PARITY_STRICT=1` allows none, which is the milestone's acceptance check and stays unchanged. The counts are orewyn's own output, not Mojang data.

## Consequences

A change that makes the features worse fails the check. A change that makes them better does not lower the counts by itself: write the baseline again in the same commit. A small regression inside the slack is not seen here; the synthetic-world tests of `orewyn-vanilla-gen` compare single features exactly. The baseline and this slack go away when the check passes in strict mode.
