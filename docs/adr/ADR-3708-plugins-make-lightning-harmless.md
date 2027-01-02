# ADR-3708. A plugin can make a lightning strike harmless

## Context

A cancel of `orewyn:world/lightning-strike` ([ADR-0433](ADR-0433-plugins-decide-lightning-strikes.md)) drops the whole strike, so a plugin that wants a bolt without harm has to cancel it and strike again, which raises a second event and draws again.

## Decision

The event has the value field `harmless`, which a plugin sets to 1 or 0. A harmless bolt is the one that a trap springs with: seen and heard, no fire, no hurt, and it still powers a lightning rod. Without a decision the cause of the strike decides.

## Consequences

The field changes the bolt only. The skeleton trap of a storm strike and the thunder of a trident stay.
