# 0189. Comparing with the vanilla server

Status: accepted

## Context

orewyn must be at least 2x more efficient than the vanilla Java server and strive for 5x. The bench gate ([ADR 0058](0058-the-bench-gate-in-the-commit-checks.md)) only compares orewyn with itself, and its time margins (200 %) are too wide to see a 2x regression.

## Decision

- `cargo xtask compare --accept-eula` runs vanilla and orewyn in turns on the same machine, with the same seed, spawn chunk, view distance and simulated player. Every compared metric is a cost, and the result is vanilla's median divided by orewyn's.
- Vanilla is narrowed to what orewyn does: the data pack of the terrain reference set (no features), no structures, no mobs, no random ticks, no time or weather. It keeps its default JVM flags and a 2 GiB heap limit.
- Where four or more cores exist, `taskset` pins the server under test to all but one core and the players to the last.
- `bench/compare.toml` holds the target (2x), the stretch (5x) and a floor for each metric that holds today. A run fails when a ratio is below its floor, after as many rounds again confirm it. `--require-target` also fails below 2x. Floors are only raised, or lowered with the reason in the commit.
- The comparison is not part of `cargo xtask check`: it needs Java 25, the EULA and several minutes for each round.

## Consequences

- The gap to the target is a number that can be repeated, and a ratio once reached is held.
- Ratios are far less tied to one machine than absolute times, but not independent of it: core count changes how both sides scale.
- Vanilla still does some work that orewyn does not (entity ticking for players, more chunk statuses around the view), so a ratio near the target is not yet proof of it. As orewyn gains features, entities and ticks, the narrowing is removed.
