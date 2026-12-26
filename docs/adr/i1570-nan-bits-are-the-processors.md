# i1570. The bits of a NaN are those of the processor

Status: accepted

## Context

Wasmtime can make every NaN that a float operation returns the same bit pattern. The host had this on, so that a plugin gives the same bytes on every processor. The price is a check after each float operation, also when no NaN ever appears.

The terrain step of world generation, built as WebAssembly, took 13.7 ms a chunk with it (11.4 to 18.5) and 9.3 ms without (6.4 to 13.2): the median and the range of 18 rounds each, in turns, on one shared core. The blocks and biomes of 320 chunks were the same.

## Decision

The host turns NaN canonicalisation off for every plugin. Relaxed SIMD stays off.

## Alternatives

- **On for plugins that ask for it.** It needs a second engine and a manifest key, for a difference that no plugin is known to need. A plugin that needs fixed bits writes its own constant when `is_nan()` is true.

## Consequences

- Only the bits of a NaN can differ: its sign and its payload. Whether a value is a NaN, and every other float result, stays the same on every processor.
- A plugin sees the difference only when it looks at the bits, for example with `to_bits`, `copysign` or `is_sign_negative`, or when it sends or stores a NaN.
- The bits can differ between processor families: x86-64 makes a NaN with the sign bit set, and AArch64 one without. A new version of Wasmtime can change them too, when it orders the operands of an operation differently.
- A replay on the same machine with the same orewyn runs the same machine code on the same inputs, so it gives the same bytes. A test replays a plugin that sends the bits of its NaN values. A recording from another processor family can differ at the first tick in which a plugin sends or stores a NaN.
