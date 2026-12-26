# ADR-0283. The redstone engine names its sounds

## Context

Note blocks, bells and copper bulbs sound at a point inside a redstone hook, not as a result of a state change. The engine knows no sound IDs and no packets.

## Decision

The engine calls `Host::noise` with what sounds (`Noise`). The running world's host turns it into an `Effect` with the IDs of the behaviour report; note blocks use `Effect::Record`, which the edge sends in the records category. The instrument that a block gives a note block is in the block report (`BlockReport.java`); the engine asks the host for it and decides the instrument as vanilla does.
