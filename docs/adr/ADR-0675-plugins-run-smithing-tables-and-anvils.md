# ADR-0675. Plugins run smithing tables and anvils

## Context

[ADR-0563](ADR-0563-plugins-run-station-blocks.md) lets a plugin run furnaces, brewing stands and enchanting tables. Smithing tables and anvils stayed with the core. Their clicks are worked out on a board that cannot call a plugin.

## Decision

- Two station hooks join `orewyn:block/station`: `smith` for the smithing table and `forge` for the anvil, the chipped anvil and the damaged anvil. A plugin claims each block on its own.
- `smith` gets the template, base and addition that are there, one of each, and answers with the result. The core takes one of each.
- `forge` gets the player, whether they pay no levels, both slots with their counts and the typed name. It answers with the result, the levels and how many of the addition are used up. The core takes the whole input, the levels and the wear.
- The kernel asks before it works out a click or a screen. The answer holds only for the inputs that it was given: the exact stacks of an anvil, the same items in any count for a smithing table, so that a shift click repeats. The screen that follows asks again.
- A claimed block uses no vanilla rule, also with `vanilla:crafting` on. A station that a plugin opens with no block keeps the core's rules. A failed call shows no result.
- A claimed smithing table takes any item in any slot. A shift click fills the template, base and addition in that order.

## Consequences

- A plugin must answer the same for the same arguments, as with enchanting offers: a click is checked against a fresh answer.
- A click that changes the inputs and then takes the result in one go is not possible: the new inputs have no answer yet.
- A taken result of a claimed smithing table counts for no recipe advancement.
- A client takes nothing from an anvil that costs no level, so the levels are at least 1.
