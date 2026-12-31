# ADR-3521. A required check refuses what it did not answer about

## Context

`cancel` of the events that carry a player's text fails open, so chat, a sign, a book or a command goes through while the plugin that moderates it traps, hangs or gives an answer that does not count. [ADR-3216](ADR-3216-chat-waits-for-a-plugin-that-holds-it.md) covers chat alone and only failed calls. A paused plugin protects nothing ([ADR-0663](ADR-0663-a-plugin-that-keeps-trapping-is-paused.md)).

## Decision

- A plugin sets `closed = true` on a subscription to an event of the host, or of its own, that has a `cancel` field and that it decides.
- The event is cancelled when the plugin gives no valid answer: the call traps, fails or misses the hard deadline, the answer has no decisions for the event or the wrong number of them, or one decision is dropped, such as a text that is too long. The cancel counts as one of the admin band, so no Allow lifts it.
- `hold = true` on chat cancels for the same reasons, and the line then waits as before. No plugin reacts to a line that waits.
- A plugin with such a subscription is critical ([ADR-0592](ADR-0592-a-critical-plugin-is-never-stopped.md)): it is never paused, and a toggle or a removed package applies at the next start. The start stops when it is on and does not load or lacks an approval.
- A line of the console, of RCON or of a function needs no answer, so that an admin can always act.
- The player is told that a chat line, command, sign or book was not checked. The admin gets one `orewyn::alert` error when it begins, and another only after a minute without a missing answer.
- The SDK leaves the batch out when no handler is for the event. The host then knows that a manifest names an event that the code does not check.

## Consequences

- While such a plugin fails, players cannot do what it checks. A plugin that traps on one text refuses only the texts of the same call.
- With `closed` on `orewyn:player/command` a missing answer refuses every command that a player types, also of an operator (#3525 narrows this).
- An admin who turns the plugin off in the config chose to run without the check, and the instance starts.
