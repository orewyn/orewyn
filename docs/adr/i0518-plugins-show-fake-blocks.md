# i0518. Plugins show fake blocks

Status: accepted

## Context

A plugin wants to show one player blocks that the world does not have: a preview of a build, a selection outline, a private door, a sign with a text for that player. Bukkit's `sendBlockChange` sends the packet and nothing more, so the block is gone as soon as the chunk is sent again or the real block changes, and each plugin sends it again itself.

## Decision

`host:display/write` gets `fake-blocks`, `fake-sign`, `clear-fake-blocks`, `clear-all-fake-blocks` and `block-crack`. No new contract or permission: they only change what a client shows.

The kernel keeps the fakes of each player, one for each plugin and position, the last one shown. The edge holds a copy of what shows, sends it after each chunk that it sends, and leaves fake positions out of the block changes it forwards. Nothing else sees a fake: not the chunk store, other players, plugins, physics or saving. Clearing sends the real blocks and block entities of the loaded chunks from the kernel. The fakes end when the plugin stops or leaves a reload, when the player leaves, and when the player enters another world. A sign takes its block state from the plugin, so the call can check that it is a sign.

A crack is not kept: the client drops it by itself after 20 seconds, so a plugin sends it again. Its ID is negative and made of the plugin and the position, so it is no entity's and two cracks do not replace each other.

## Consequences

The server validates movement against the real blocks. A player stops at a fake wall in its own client, but a player on a fake floor or in a fake hole disagrees with the instance and may be set back. The guide says so.

Each player is shown a fake at 32768 positions at most; more are left out without an error, as the call cannot see the kernel's state.
