# ADR-0469. A sign's click events reach plugins

## Context

Vanilla runs a sign's `run_command`, `show_dialog` and `custom` click events, with the player as operator of level 2 and in silence, only when its block entity has `allow_op_features`. The kernel does not run a plugin command: the plugin hears an event.

## Decision

- A sign follows vanilla for built-in commands.
- The kernel reads the commands through `SignFormat`, so it reads no NBT.
- Who may give a sign commands is who may write block entity data: operators, plugins and the saved world.
- `orewyn:player/command` carries `sign`, the position of the sign whose click runs the line. The kernel matches the line and fills in the arguments as that sign's source. The SDK's `Command::reply`, and so the value that a command method returns, says nothing for it.
- The event `orewyn:player/custom-click` carries a `custom` click: the ID, the payload as SNBT and the sign. A click that the client makes itself and that is none of the instance's own raises it too, with no sign, so the buttons of a dialog that a sign opens reach plugins.
- A dialog written in a sign is sent as it is written. A dialog ID is looked up in the dialog registry, and an unknown one does nothing.

## Consequences

- A plugin command runs one tick after the built-in commands of the same sign.
- `ctx.tell` is heard, so a plugin checks `sign` to keep silent.
- A `custom` click of the client is a claim of the client, so a plugin checks what it acts on.
- A command that must look up an unknown player's name does nothing from a sign, and `execute` runs no plugin command.
