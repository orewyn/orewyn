# i0240. The redstone engine names its sounds

Status: accepted

## Context

Note blocks, bells and copper bulbs sound at a point inside a redstone hook, not as a result of
a state change that `change_effect` could read afterwards. The engine knows no sound IDs and no
packets, and the in-memory host of the circuit tests needs neither.

## Decision

The engine calls `Host::noise` with what sounds (`Noise`). The running world's host turns it into
an `Effect` with the IDs of the behaviour report; note blocks use `Effect::Record`, which the edge
sends in the records category. The instrument that a block gives a note block is in the block
report (`BlockReport.java`), and the engine asks the host for it, so the engine decides the
instrument as vanilla does and the circuit cases check it.

## Consequences

A new sound of a redstone block is one `Noise` variant and one row of the report. Data extracted
before this change has no instruments and no sounds: run `cargo xtask extract-data` again.
