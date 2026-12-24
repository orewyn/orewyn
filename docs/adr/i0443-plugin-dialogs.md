# i0443. Plugin dialogs

Status: accepted; its contract, its one type and its buttons are replaced by [ADR i0561](i0561-every-kind-of-dialog.md)

## Context

A minigame needs forms: a join screen, settings, a shop with inputs. Vanilla has a dialog screen for this, with text, inputs and buttons. A button can run a command, open a link or send a custom click back. The answer is client data.

## Decision

- A new host contract `host:dialogs@0.1.0`, interface `write`, permission `host:dialogs/write`: `show(player, dialog, title, body, inputs, buttons)` and `close(player, dialog)`. Each plugin numbers its own dialogs, as with menus ([ADR 0128](0128-plugin-menus.md)). The lists cross as bytes, because contract values have no records.
- Every dialog is a vanilla `multi_action` dialog and every button is a custom click that the edge builds. A plugin cannot give a button its own action, so it cannot make a player run a command.
- A click raises `orewyn:player/dialog-answer`, a client event ([ADR 0132](0132-client-events.md)) that carries the plugin ID, the dialog number, the button and one value for each input.
- The edge takes an answer only for the dialog that it showed last, once. Each shown dialog has a number that its buttons carry, so a late click on an earlier one is dropped. A value of another type, a text that is too long, an option that was not offered or a number outside the slider drops the whole answer. The packet carries at most 65536 bytes of payload.
- `/dialog show <targets> <dialog>` shows a dialog of the dialog registry of the vanilla data and `/dialog clear <targets>` closes what is shown, at level 2.

## Consequences

- A dialog that the player closes with Escape says nothing, so there is no closed event.
- A dialog is closed by the click that answers it. Screens that stay open and redraw need more settings ([issue #537](https://github.com/orewyn/orewyn/issues/537)).
- The other dialog types, item bodies and button actions of vanilla are not in the contract yet.
- `/dialog show` takes an ID only, not an inline definition.
