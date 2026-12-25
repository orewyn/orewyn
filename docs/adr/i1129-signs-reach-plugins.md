# i1129. A sign's click events reach plugins

Status: accepted, supersedes [i1111](i1111-signs-run-only-built-in-commands.md)

## Context

Vanilla runs a sign's `run_command`, `show_dialog` and `custom` click events, with the player as operator of level 2 and in silence, only when the sign's block entity has `allow_op_features`. A plugin command of orewyn is not run by the kernel: the plugin hears an event, which until now was that of the line a player typed, at that player's own level.

## Decision

- `orewyn:player/command` carries `sign`, the position of the sign whose click runs the line. The kernel matches the line and fills in the arguments as that sign's source. The SDK's `Command::reply`, and so the value that a command method returns, says nothing for it.
- A new event, `orewyn:player/custom-click`, carries a `custom` click: the ID, the payload as SNBT and the sign. A click that the client makes itself and that is none of the instance's own raises it too, with no sign, so the buttons of a dialog that a sign opens reach plugins.
- A dialog written in a sign is sent to the client as it is written. A dialog ID is looked up in the dialog registry, and an unknown one does nothing.

## Consequences

Signs of vanilla maps work with plugins. A plugin command runs one tick after the built-in commands of the same sign. A plugin that answers a sign's command with `ctx.tell` is heard, so it checks `sign` to keep silent. A `custom` click of the client is a claim of the client, so a plugin checks what it acts on. A command that must look up an unknown player's name still does nothing from a sign, and `execute` still runs no plugin command.
