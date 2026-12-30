# ADR-3422. Plugins say what goes into a claimed composter

## Context

Composting is survival behaviour, so a plugin must be able to run a composter ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). A claim of `use` covers the click of a player, but what a hopper, a dropper or another plugin put in still went by the rule of the core.

## Decision

- `compost` is a hook that a composter can claim ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)). The core asks it for one item at a time, and only the name of the item.
- The plugin answers whether the item went in, and sets the block itself. The core takes the item from where it came.
- The claim replaces the core's rule, also the refusal of items that do not compost and of a full composter. A plugin that fails takes nothing.
- A `compost` hook cannot write into a claimed composter, so that it is not asked again from its own call without end.

## Consequences

- A claim of another hook alone, such as `use`, leaves what containers put in to the core.
- Taking the bone meal of a ready composter stays with the core.
- A hopper asks in each tick while its item is refused.
