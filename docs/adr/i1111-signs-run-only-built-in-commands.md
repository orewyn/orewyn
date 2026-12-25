# i1111. Signs run only built-in commands

Status: superseded by [i1129](i1129-signs-reach-plugins.md)

## Context

Vanilla runs the `run_command` click events of a sign with the player as operator of level 2, without telling anyone, and only when the sign's block entity has `allow_op_features`. A plugin command of orewyn is not run by the kernel: the plugin hears the event of the line that a player typed, at that player's own level.

## Decision

A sign follows vanilla for built-in commands. It runs no plugin command, as `execute` runs none. The kernel reads the commands through `SignFormat`, so it reads no NBT.

## Consequences

Sign menus of vanilla maps work. A sign cannot open what a plugin offers, until an event carries a command's source; `execute` needs the same. Who may give a sign commands stays who may write block entity data: operators, plugins and the saved world. A command that must look up an unknown player's name does nothing from a sign.
