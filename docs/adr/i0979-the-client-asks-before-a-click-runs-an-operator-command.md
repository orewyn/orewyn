# i0979. The client asks before a click runs an operator command

Status: accepted

## Context

A dialog button that runs a command needs the permission `host:dialogs/commands` ([ADR i0561](i0561-every-kind-of-dialog.md)). A click on a span of text runs one without it ([ADR i0509](i0509-rich-text-parts.md)), and so does a click in a written book, which a plugin can hand out as an item and a player can bring from an old world. The instance cannot tell a command from a click from a typed one.

What we found in the client of 26.4.1:

- Every command from a click, in chat, in a book or on a dialog button, goes through one method, `ClientPacketListener.sendUnattendedCommand`.
- It shows the whole command and asks "Are you sure?" when the command needs a node of the command tree that carries the flag `restricted`. It also asks when it cannot parse the command, and refuses to send one that signs a chat message.
- The vanilla server sets the flag on each node that a player without permissions could not use. orewyn never sets it, so the client never asks an operator.

## Decision

- The command tree marks as `restricted` each node that a sender of operator level 0 may not use, of built-in and plugin commands alike, as vanilla does.
- `host:dialogs/commands` goes. A dialog button runs a command under the rules of a click on text: one line, at most 256 characters, with the permissions of the player who clicks.
- A click that runs a command needs no permission of its own, wherever the plugin puts it.

The order matters: the permission goes in the same change that sets the flag, or after it, never before.

## Alternatives

- One permission for buttons and text. The host could check the texts that a plugin sends, but not books and block entities: a plugin that sorts an inventory writes back a book that it did not make, and refusing or changing it would lose the player's item. A plugin without the permission could still hand out a book that runs a command, so the permission would promise more than it holds. It would also be asked for by most plugins with clickable text, and approved without reading.
- Keep the permission for buttons only. It guards one of three ways to the same result.

## Consequences

- An operator sees the exact command before it runs, whoever wrote the click: a plugin, a book or a world. A plugin's button that runs an operator command asks too, as in vanilla.
- What stays open: a click can run a command that every player may run, such as one of another plugin that pays money, without asking. Its plugin can give it an operator level, or ask the player itself. The instance logs each command with the player's name.
- The protection is the client's. A player who changes the client to skip the question takes that risk with their own rights only.
- A plugin that wants to hear a click, not run a command, waits for [#510](https://github.com/orewyn/orewyn/issues/510).
