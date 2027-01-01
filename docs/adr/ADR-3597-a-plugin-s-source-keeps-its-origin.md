# ADR-3597. A plugin's source keeps what it was issued with

## Context

[ADR-3566](ADR-3566-a-function-keeps-the-denials-of-the-player-who-calls-it.md) keeps a player's denials in the functions that the player calls, except where a plugin asks a higher level than the player has. A plugin that runs a line after its command has ended hands back only the level of the source that it got, so the instance took the level of a function for one that the plugin asks for. The same gap lost the rights of a sign and of a reward on such a line.

## Decision

- A source that the instance gives a plugin carries an origin: its level, and the level up to which a sign or a reward lets its lines run whatever is denied. The plugin passes it back to `host:commands/run` with the source. A source that a plugin makes has none.
- A plugin asks a higher level for a line only when it asks more than both the level of the player and that of the origin.
- What a sign or a reward gave goes with the source, up to the level of the line, during the command and after it.

## Consequences

- A line that a plugin runs for a player keeps the rights of what started the source, whenever it runs, as long as the plugin keeps the source.
- A plugin that makes a new source, or that raises the level above its origin, answers for the line as before.
- A plugin that changes the sender of a sign's source gives the other player the sign's rights. It could run the line for nobody with the same effect.
- The origin is not signed. A plugin that forges one gets no more than a plugin with `host:commands/run` already has.
