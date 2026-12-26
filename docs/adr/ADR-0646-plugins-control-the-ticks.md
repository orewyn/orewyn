# ADR-0646. Plugins set the tick rate, freeze, step and sprint

## Context

orewyn leaves `/tick` to plugins ([#1739](https://github.com/orewyn/orewyn/issues/1739)), and the kernel had no way to stop or speed up the game. The test harness could only freeze the ticks of blocks.

## Decision

`host:instance/manage` has `set-tick-rate`, `set-frozen`, `step` and `sprint`, behind a permission of its own, and `host:instance/read` has `ticking`, which gives what they set. The settings are of the whole instance, as in vanilla, and none is saved.

A frozen game leaves out what vanilla leaves out: the ticks and random ticks of blocks, block entities, entities other than players, spawning, the world time, the weather, the world border and the expiry of chunk tickets. Players and plugins act as before. Plugin systems, timers and events still run, so that a plugin can end the freeze. Clients get `ticking_state` and `ticking_step`.

A step that is asked of a game that is not frozen does nothing, rather than failing the call: a call is queued, and the freeze of the same call has not applied yet.

## Consequences

- Entities of a plugin stand still with the rest, but the plugin's own systems run. A plugin that moves things itself reads `ticking` and waits.
- A minecart that a player rides stands still too, which vanilla moves.
- A plugin that traps or is turned off leaves the ticks as it set them, until a restart or another plugin changes them.
- A sprint runs ticks without pause, so it takes a core until it ends. The permission is how an admin decides who may.
