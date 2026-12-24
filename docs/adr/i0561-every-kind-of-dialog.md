# i0561. Every kind of dialog

Status: accepted; the permission `host:dialogs/commands` is replaced by [ADR i0979](i0979-the-client-asks-before-a-click-runs-an-operator-command.md)

## Context

[ADR i0443](i0443-plugin-dialogs.md) showed one type of dialog, a `multi_action` form whose every button answers. Vanilla has five types, items in the body, settings, and buttons that do something in the client. Some of those act for the player.

## Decision

- `host:dialogs@0.2.0`, `show(player, dialog, definition)`: the whole dialog is one packed definition, because contract values have no records and every part nests. The SDK API of 0.1.0 still compiles.
- A dialog that another leads to (an entry of a list, or what a button shows) is inline in the definition, with a number of its own for its answers. Plugins cannot register dialogs, so there is no other way to name one. At most 32 dialogs, 4 deep, 256 KiB.
- The edge takes an answer for the dialog it showed last or one inside it. An answer to a dialog that closes on a click ends them all; one that stays open (`none`, `wait_for_response`) answers again, under the packet budget of the player.
- The host refuses what the client would refuse, so that a plugin cannot disconnect a player: a stay-open dialog that pauses, a template that names no input, an empty value.
- Actions that act for the player:

| Action | Who decides | What limits it |
|---|---|---|
| Open an address | The player: the client shows the address and asks | `http` and `https` only |
| Copy to the clipboard | The player, by the click; it overwrites the clipboard without asking | 4096 characters |
| Suggest a command | The player, who must send it | One line, 256 characters |
| Run a command | The admin, who approves `host:dialogs/commands`, and the player, by the click | One line, 256 characters; the client substitutes and escapes input values |

- A click on a span of text ([ADR i0509](i0509-rich-text-parts.md)) can run a command without this permission, in a dialog as in chat. The permission covers buttons, their templates included; [ADR i0979](i0979-the-client-asks-before-a-click-runs-an-operator-command.md) decides that neither needs it.
- A command from a button runs with the player's permissions, and the instance cannot tell it from a typed one. A button's label need not say what it runs, so the permission is what protects an operator. It has no import of its own: the host checks it for each definition, as `host:http/serve` is checked beside its import.

## The six questions of the security standards

- Largest input: 256 KiB, checked before it is read; every list and string has its limit.
- What it costs: one pass over the definition; a tree of at most 32 dialogs.
- Who can send it: a plugin with `host:dialogs/write`; an answer only from the player it was shown to.
- What it can reach: nothing new on the instance but the commands the player may run, behind `host:dialogs/commands`.
- Bad input: an error to the plugin; a bad answer is dropped.
- Default: no plugin has either permission unless it asks and the admin approves.

## Consequences

- Widths, columns and slider label formats stay at vanilla's defaults.
- `orewyn::model` may use `orewyn::wire`: the compound of an item stack moved to the model, since world files and dialogs both write it.
- A dialog that a button or a list shows is opened by the client, so the plugin hears nothing until it answers.
- A plugin built for `host:dialogs@0.1.0` must be built again.
