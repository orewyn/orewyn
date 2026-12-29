# ADR-2748. Plugins say what a dispenser does to a claimed block

## Context

Taking honey from a hive with a dispenser is survival behaviour, so a plugin must be able to do it ([ADR-0745](ADR-0745-plugins-run-looms-and-cartography-tables.md)). A plugin could claim the dispenser and then had to run every dispense behaviour itself, or claim the hive and never hear of the dispenser.

## Decision

- `dispense` is a hook that a block can claim ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)). The block is the one in front of the dispenser, not the dispenser.
- The core asks it for every item that such a dispenser gives out, before its own behaviour of the item. Droppers do not ask.
- The plugin answers what the use costs, or nothing to leave the dispense to the core. It changes the world itself. The core changes the dispenser, as for its own behaviours.

## Consequences

- One plugin decides for a block and every item. A plugin that wants only some items answers nothing for the rest.
- A dispenser that uses an item on an entity in a claimed block asks the plugin first too.
- The costs are those that the core's own behaviours have. An item with components cannot be given back.
