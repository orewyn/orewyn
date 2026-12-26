# ADR-0141. orewyn is compared with the vanilla server on the same machine

## Context

orewyn must be at least 2x more efficient than the vanilla Java server and strive for 5x. A benchmark that compares orewyn only with itself cannot show that.

## Decision

- `cargo xtask compare --accept-eula` runs vanilla and orewyn in turns on the same machine, with the same seed, spawn chunk, view distance and simulated player. Every compared metric is a cost, and the result is vanilla's median divided by orewyn's.
- Both run a flat world. Vanilla is narrowed to what that needs: no features, structures, mob spawning, random ticks, time or weather. It keeps its default JVM flags and a 2 GiB heap limit.
- Where four or more cores exist, `taskset` pins the server under test to all but one core and the players to the last.
- `bench/compare.toml` holds the target (2x), the stretch (5x) and a floor for each metric that holds today. A run fails when a ratio is below its floor, after as many rounds again confirm it. `--require-target` also fails below 2x. Floors are only raised, or lowered with the reason in the commit.
- The comparison is not part of `cargo xtask check`: it needs Java 25, the EULA and several minutes for each round.

## Consequences

Ratios depend less on the machine than absolute times, but core count changes how both sides scale. Vanilla still does some work that orewyn does not, so a ratio near the target is not proof of it.
