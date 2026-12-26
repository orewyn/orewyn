# ADR-0175. The instance owns every inventory, and a click is a request

## Context

A client predicts what its clicks do. A server that trusts the prediction duplicates items.

## Decision

- The kernel holds every slot and the cursor. A click carries only the window, slot, button and mode; the client's predicted slots and carried item are ignored.
- One pure engine (`kernel/inventory/click`) works out every click on a list of slots with rules, for every inventory screen. A property test checks that no sequence of survival clicks makes or loses an item.
- After every click the client gets the whole window again. A click on another window, or on a block that changed or is out of reach, is not carried out.
- Items come from a client only in creative mode. Plugin menus with no open slot stay in the edge and never touch the engine ([ADR-0444](ADR-0444-open-menu-slots.md)).
- Clicks apply one after another on the tick, so two players on one chest cannot take the same stack.

## Consequences

No duplication through packets. A full resend costs more bandwidth than vanilla's changed slots.
