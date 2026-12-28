# ADR-0780. Dialogs of packs lead to each other by a click that the instance answers

## Context

[ADR-0749](ADR-0749-plugins-use-predicates-item-modifiers-and-dialogs.md) sends a pack dialog with each dialog that it names put in its place, so dialogs cannot lead back to each other. Sending the dialogs of packs in the registry that a client gets when it joins would need a full check of each file, because one broken file would then break every join.

## Decision

- A dialog of a pack is sent inline without the dialogs that its buttons and texts show. Each such `show_dialog` becomes a `custom` click with the ID `orewyn:pack-dialog` and the ID of the dialog as its payload.
- The instance keeps the dialogs that such clicks lead to while the dialog is open, and answers a click with one of them. It answers no other ID.
- The entries of a `dialog_list` stay inline. A tag of dialogs that names them is replaced by its members, those of packs too. A list that holds itself is refused.
- One showing reads at most 32 dialogs and 1 MiB of files, and lists nest at most 4 deep. A file is at most 256 KiB.
- The dialog registry of clients holds vanilla's dialogs only, so [ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md) stays.

This replaces the second half of the third point of the decision of ADR-0749.

## Consequences

- Showing the next dialog takes a round trip to the instance.
- A broken file disconnects only the player who is shown it.
- A dialog that a client keeps across a new showing or a respawn no longer leads anywhere.
- The pause screen and the quick actions of the client do not list the dialogs of packs.
