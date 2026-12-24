# i0522. Plugins cause what vanilla causes

Status: accepted

## Context

Plugins need explosions, lightning, natural drops, bone meal and tree growth (#522). The kernel already does all of them for its own causes, and `set` writes raise no events.

## Decision

- Five functions of `host:blocks/write`, under its permission: a plugin that may set any block, lava included, gets no new power worth a permission of its own.
- Each goes the kernel's own path, so plugins hear the same events and protections that cancel them apply. There is no flag to skip them.
- A plugin causes at most 16 explosions of at most power 16 and 256 of the rest in one tick, so that one plugin cannot fill the kernel's 128 explosions of a tick. Nothing happens where no chunk is loaded.
- Block providers say what bone meal and whole trees do, through `Grows`, a part of `BlockBehaviour`.

## Consequences

A protection plugin that cancels `block/explode` or `block/grow` also stops other plugins. A handler of such an event that causes it again runs every tick until it stops itself; the per-tick caps bound it. `break-naturally` raises no event, because no vanilla cause without a player does.
