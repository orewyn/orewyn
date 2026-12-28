# ADR-0826. The provider of mobs uses up what a mob holds

## Context

A mob that eats what it carries, as a fox does, takes one item out of its hand. The gear of a mob belongs to the instance, and `throw_item` of [ADR-0735](ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md) drops the stack instead.

## Decision

- `consumes` of the answer of `think` takes one item off the stack in the main hand, after `throw_item` and before `take`.
- The instance does nothing else with it: no effect of food, sound, particle or remainder such as a bowl.
- A fox's poses are keys of the looks of [ADR-0726](ADR-0726-the-provider-of-mobs-sets-how-they-look.md), so NPCs have them too.

## Consequences

- What eating does is the mind's to do.
- A provider cannot use up the off hand or a piece of armour.
