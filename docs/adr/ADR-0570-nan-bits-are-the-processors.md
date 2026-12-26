# ADR-0570. The bits of a NaN are those of the processor

## Context

NaN canonicalisation in Wasmtime gives a plugin the same bytes on every processor, at the price of a check after each float operation that makes world generation much slower. A per-plugin choice would need a second engine and a manifest key that no plugin is known to need.

## Decision

The host turns NaN canonicalisation off for every plugin. Relaxed SIMD stays off.

## Consequences

- Only the sign and payload of a NaN can differ. Whether a value is a NaN, and every other float result, is the same on every processor. A plugin sees the difference when it looks at the bits or sends or stores a NaN; one that needs fixed bits writes its own constant when `is_nan()` is true.
- The bits can differ between processor families and between versions of Wasmtime.
- A replay on the same machine with the same orewyn gives the same bytes. A recording from another processor family can differ from the first tick in which a plugin sends or stores a NaN.
