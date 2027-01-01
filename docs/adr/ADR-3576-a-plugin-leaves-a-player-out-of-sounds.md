# ADR-3576. A plugin leaves a player out of a sound and a level event

## Context

A client that uses an item on a block plays the sound and the particles itself. A plugin that does the use ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)) played them to everyone near, so that player got them twice.

## Decision

`host:blocks/write` has `level-event-except` and `host:display/write` has `world-sound-except`. Each is the function without `-except`, with one player who does not get it. As for what the core plays, players who do not see the left-out player do not get it either. They are functions of their own, so no compiled plugin changes.

## Consequences

One call leaves out one player, who stands for the one who acts: it is no filter of who hears. A block hook uses the same calls, and `level.effect` has no such variant.
