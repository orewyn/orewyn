# ADR-0439. The client asks before a click runs an operator command

## Context

A click on text, in chat, a written book or a dialog button, runs a command that the instance cannot tell from a typed one, and a player can bring a book from an old world. The client asks "Are you sure?" only for command tree nodes flagged `restricted`, so a permission on one way to click would guard nothing.

## Decision

- The command tree marks as `restricted` each node that a sender of operator level 0 may not use, of built-in and plugin commands alike, as vanilla does.
- A click that runs a command needs no permission of its own, wherever the plugin puts it. A dialog button follows the rules of a click on text: one line, at most 256 characters, with the permissions of the player who clicks.

## Consequences

- An operator sees the exact command before it runs, whoever wrote the click.
- A click can run, without asking, a command that every player may run, such as one of another plugin that pays money. That plugin can give it an operator level or ask the player itself. The instance logs each command with the player's name.
- The protection is the client's: a player who changes the client risks only their own rights.
