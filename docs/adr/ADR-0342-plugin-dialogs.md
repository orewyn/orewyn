# ADR-0342. A dialog answer is a client event that the edge checks

## Context

A plugin's forms are vanilla dialogs, and the answer to one is client data.

## Decision

- The host contract `host:dialogs`, interface `write`, has the permission `host:dialogs/write` and shows and closes dialogs. Each plugin numbers its own dialogs, as with menus ([ADR-0099](ADR-0099-plugin-menus.md)).
- An answer raises `orewyn:player/dialog-answer`, a client event ([ADR-0103](ADR-0103-client-events.md)) that carries the plugin ID, the dialog number, the button and one value for each input.
- The edge takes an answer only for what it showed last ([ADR-0388](ADR-0388-every-kind-of-dialog.md)). Each shown dialog has a number that its buttons carry, so a late click on an earlier one is dropped.
- A value of another type, a text that is too long, an option that was not offered or a number outside the slider drops the whole answer. The packet carries at most 65536 bytes of payload.
- `/dialog show <targets> <dialog>` shows a dialog of the dialog registry of the vanilla data and `/dialog clear <targets>` closes what is shown, at level 2.

## Consequences

A dialog that the player closes with Escape says nothing, so there is no closed event. `/dialog show` takes an ID only, not an inline definition.
