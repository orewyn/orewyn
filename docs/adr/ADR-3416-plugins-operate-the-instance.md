# ADR-3416. Plugins stop and save an instance through a permission of their own

## Context

The commands that operate the instance move to plugins ([#3413](https://github.com/orewyn/orewyn/issues/3413)). A save runs between the calls of plugins, so a call cannot return whether it wrote everything.

## Decision

`host:instance/operate` holds `stop`, `save-all`, `set-autosave` and `set-idle-timeout`, apart from the ticks of `host:instance/manage`. Each applies at the end of the phase of the tick, and one save serves all that asked there. `save-all` returns a number, and the answer is a host message to the asking plugin, as for an HTTP request. `autosave` is a read of `host:instance/read`. A game instance of a cluster refuses `set-idle-timeout`.

## Consequences

A plugin learns the result of its save in a later tick, and keeps who asked. Neither switch is saved. A plugin with the permission can stop the instance at any time.
