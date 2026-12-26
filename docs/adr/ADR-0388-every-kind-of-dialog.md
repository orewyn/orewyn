# ADR-0388. Plugins show every kind of vanilla dialog as one packed definition

## Context

Vanilla has five dialog types with items, settings and buttons that act in the client, some of them for the player. Contract values have no records, and every part of a dialog nests.

## Decision

- `host:dialogs@0.2.0` has `show(player, dialog, definition)`: the whole dialog is one packed definition.
- A dialog that another leads to is inline in the definition, with its own number for its answers, because plugins cannot register dialogs. At most 32 dialogs, 4 deep, 256 KiB, checked before the definition is read; every list and string has its limit.
- The edge takes an answer only from the player the dialog was shown to, for the dialog it showed last or one inside it. An answer to a dialog that closes on a click ends them all. One that stays open (`none`, `wait_for_response`) answers again, under the player's packet budget.
- The host refuses what the client would refuse, so that a plugin cannot disconnect a player: a stay-open dialog that pauses, a template that names no input, an empty value.
- A bad definition is an error to the plugin; a bad answer is dropped.
- Showing needs `host:dialogs/write`. Actions that act for the player:

| Action | Who decides | Limit |
|---|---|---|
| Open an address | The player: the client shows it and asks | `http` and `https` only |
| Copy to the clipboard | The player, by the click; it overwrites without asking | 4096 characters |
| Suggest a command | The player, who must send it | One line, 256 characters |
| Run a command | The player, by the click ([ADR-0439](ADR-0439-the-client-asks-before-a-click-runs-an-operator-command.md)) | One line, 256 characters; the client substitutes and escapes input values |

## Consequences

- Widths, columns and slider label formats stay at vanilla's defaults.
- The client opens a dialog that a button or a list shows, so the plugin hears nothing until it answers.
