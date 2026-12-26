# 0176. Circuit cases are data, and vanilla records them

Status: accepted

## Context

The expected states on each tick must come from vanilla, and the cases must run against any
engine (the fast redstone milestone adds a second one). [ADR 0133](0133-recorded-vanilla-results-as-test-data.md)
permits committed recordings.

## Decision

A case is a JSON file: blocks, inputs per tick, what to watch and the number of ticks.
`cargo xtask behaviour-record` starts the vanilla server in this process's JVM, freezes the
ticks, steps them one at a time and writes `tests/recordings/`, with the facts of each block
state that the test world needs. The test compares the two.

## Consequences

The commit checks need no vanilla server. A changed case needs a new recording. The harness
lives in `orewyn-redstone` because the block case harness of the breaking and placing milestone does not exist yet; that milestone and
the plugin should take over this case format instead of adding another one.
