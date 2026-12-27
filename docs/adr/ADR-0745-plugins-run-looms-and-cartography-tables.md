# ADR-0745. Plugins run looms and cartography tables, and the core only gives the capability

## Context

The client fixes which items fit a loom and a cartography table and what they make, so [ADR-0717](ADR-0717-plugins-run-grindstones-and-the-core-runs-looms.md) put both in the core. They are still survival behaviour, and behaviour in the core overlaps with the plugins that provide vanilla survival.

## Decision

- Looms and cartography tables are a plugin's, like the other stations. This replaces what ADR-0717 says about them; what it says about the grindstone holds.
- Survival and vanilla gameplay behaviour is a plugin's, also where the client fixes what it does. The core gives plugins the capability, such as the screen, the slots and the hook, and does not implement the behaviour.
- The core keeps running both stations until a plugin can.

## Consequences

- A plugin answers only what the client expects, or refuses: the client shows nothing else.
- Once the behaviour has left the core, both stations make nothing on an instance with no plugin for them.
