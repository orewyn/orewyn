# ADR-4071. A plugin that runs a dispenser asks what others claim of it

## Context

A plugin that claims the dispenser could not run what other plugins claim of the block in front: `dispense` ([ADR-2748](ADR-2748-plugins-say-what-a-dispenser-does-to-a-block.md)) and `build` ([ADR-3055](ADR-3055-plugins-build-mobs-of-blocks.md)) were asked by the core's dispenser only. A component cannot be called while it is in a call, and another plugin cannot be lent the world while one holds it ([ADR-3572](ADR-3572-a-plugin-runs-its-own-hooks-inside-a-set.md)).

## Decision

- `host:blocks/level` has `ask-dispense` and `ask-build`. They only note the question.
- When the call ends, the core asks the claim, and gives the answer to `dispense-answered` or `build-answered` of the asking plugin, in the same tick. The SDK handlers are `#[orewyn::dispense_answered]` and `#[orewyn::build_answered]`, in the new trait `AskHandlers`.
- `ask-dispense` answers used with its cost, refused, or left alone. `ask-build` does what a dispenser does with a head: the claim `build`, then the core.
- A call asks at most 256 questions. Answers lead to at most 8 more calls in a row. A question of a station may not ask.

## Consequences

- The plugin writes its dispenser when the answer arrives, not in the call that asks. It reads the slot again then, because the claim may have changed the world.
- A trap of the asking call drops its questions.
- A plugin that implements the handler traits by hand adds `impl AskHandlers`.
