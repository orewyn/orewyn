# ADR-0655. A held value is due when its send is dropped

## Context

A client holds values, such as its game mode or the world border, that the kernel tells it once, on each change. A command that does not fit in the player's queue is dropped, so the client kept the old value.

## Decision

- The one place that drops a command marks the value that the command told as due for that player. No sender checks for a full queue.
- Each tick the kernel reads every due value as it is then and sends it. What does not fit is due again.
- One match names every command: its held value, or why it has none. A new command does not compile until it is placed.
- The border, the weather, the tick rate and the rules that a client follows are told outside the replay records, so their second send is left out of replay records, as the first is.

## Consequences

- A due hotbar slot waits while plugins still decide a switch of it. An allowed flight tells the abilities again.
- A value can be sent although the client has it already, when a later send of it fit. A due weather is sent as all three of its parts.
- Events are still dropped, and so is state that a read of one value cannot tell again, such as what a plugin showed, the effects of a player and a respawn.
