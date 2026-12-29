# ADR-3261. Ratchets pin counts that only fall

## Context

Every rule of `cargo xtask check` is a hard limit, so a new rule needs every breach fixed in the change that adds it.

## Decision

`ratchets.toml` pins a count for each ratchet and folder, where a folder is a crate or a folder below `test/`. `cargo xtask check` fails when a count differs from its pin, and when the pins of a ratchet add up to more than where the branch left `origin/main`. The check counts tokens, so comments and strings do not count.

## Consequences

One pin may rise when as much leaves another pin of the same ratchet. Code then moves between crates, and a change can also trade a breach in one crate for one in another. A new ratchet starts at any count.
