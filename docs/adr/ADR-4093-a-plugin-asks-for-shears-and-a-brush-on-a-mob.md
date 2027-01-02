# ADR-4093. A plugin that runs a dispenser asks for shears and a brush on a mob

## Context

A plugin that claims the dispenser could not shear or brush the mob in front. The mobs cannot be reached while a claimed block is called, because only the world's blocks are lent to it.

## Decision

- `host:blocks/level` has `ask-mob-tool` with the tool, shears or a brush. It is a question as in [ADR-4071](ADR-4071-a-plugin-asks-what-a-claim-does-to-its-dispenser.md), with the same limits.
- When the call ends, the core does what its own dispenser does with the tool, and gives the durability that the tool loses to `mob-tool-answered`, or none where it took nothing. The SDK handler is `#[orewyn::mob_tool_answered]`.
- The call acts on mobs that any plugin or none spawned, so it needs `host:entities/any` beside `host:blocks/behaviour`.

## Consequences

- The plugin damages or keeps its item when the answer arrives.
- A beehive in front is the plugin's own matter: it is a block.
- A block plugin gets the export `mob-tool-answered`, which the SDK writes.
