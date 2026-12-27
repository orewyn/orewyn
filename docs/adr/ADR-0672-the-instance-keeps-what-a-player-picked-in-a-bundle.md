# ADR-0672. The instance keeps what a player picked in a bundle

## Context

The client sends which stack of a bundle it scrolled to, and the pick is in no saved or synced component. A click on a bundle must move items inside the `bundle_contents` component, which the instance otherwise keeps without reading.

## Decision

- The instance keeps one pick for each player: the bundle as it was and the index. A click drops it, as the resent screen makes the client forget it.
- The kernel reads and writes `bundle_contents` through the stored item form that the container format already reads. A bundle with an entry that cannot be read stays shut.
- A bundle takes nothing from an output slot.

## Consequences

Two equal bundles share a pick. Vanilla lets a bundle take from an output slot; here the click does nothing. Weights are whole sixty-fourths of a bundle, exact for stack limits of 1, 16 and 64.
