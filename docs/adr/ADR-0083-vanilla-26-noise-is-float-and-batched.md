# ADR-0083. Vanilla noise is ported from 26.4.1 and computes in `float`

## Context

Parity is with the 26.4.1 server, whose noise differs from the double precision design of 1.18.

## Decision

- Perlin noise returns `float`, takes its gradient dot products in `float` and wraps coordinates every 2^25 blocks.
- Normal noise is a stack of two Perlin layers for each octave, with a `float` amplitude. Definitions with `firstOctave` and `amplitudes` go through `createParity`, which rescales them to the old normalisation.
- `get2`, `get3` and all three normalisation modes are tested bit for bit against the server's classes.
