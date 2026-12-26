# ADR-0517. A drive holds the flight

## Context

A plugin's mob must fly as the vanilla bee does and swim as the fish do ([ADR-0499](ADR-0499-fish-have-their-own-mind.md)). A second host call is rejected: it doubles the calls, and the two inputs could disagree.

## Decision

- `Drive` has `flight: Option<f32>`, sent in its byte form. `None` means that gravity pulls the body. The vanilla minds set it the same way, and `MobAction` has no flight of its own.
- `Walk::fly`, `Drive::flying` and `Walk::lift` hold vanilla's move controls once, for minds and plugins.
- The instance drops the flight of a type that neither flies (only the bee does) nor swims (the fish), so no drive takes gravity from another mob.
- The number is checked against `MAX_DRIVE` and for being finite.

## Consequences

A bee with no mind falls.
