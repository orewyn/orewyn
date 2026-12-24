# i0252. The kernel reports deeds to a port, and the instance holds the progress

Status: accepted

## Context

The kernel knows what a player does, and `vanilla::progress` knows what that earns. The layering rules keep the kernel from naming a vanilla provider, and a provider from naming the kernel.

## Decision

`orewyn::model` defines `Deed`, a neutral record of one thing a player did, and the port `Advancements`, which gives each player a `PlayerAdvancements`. The kernel tells the port of deeds and pays what it says was earned: experience, the chat message and recipes. The instance implements the port: it turns a deed into trigger events and facts, keeps the progress and reads and writes `players/advancements/<uuid>.json` in the default world.

What no action reports, the kernel looks for once a tick: the inventory against the last tick's, the blocks at the feet and head, and the dimension. Once a second it reports the player's place.

## Consequences

A new trigger is a `Deed` variant and one hook, or one arm in the instance for a fact that exists. A player with no progress costs one lookup. A change to the inventory and back within one tick is not seen. A replay runs them too: it reads the saved files, keeps what it saves in memory, and compares which criteria were obtained, not when, because the times come from the clock.
