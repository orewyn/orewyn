# ADR-3216. Chat lines wait for a plugin that holds them, and that plugin is not paused

## Context

`orewyn:player/chat` fails open, so while a plugin that filters chat or picks its readers does not answer, lines go out as if it were not there. Refusing them would stop the chat.

## Decision

- A plugin sets `hold = true` on its `orewyn:player/chat` subscription.
- A line that such a plugin did not answer about waits in a queue, and so does each later line, so none overtakes another. It is tried again each second and goes through the whole chat event.
- Such a plugin is not paused for its traps.
- The queue takes 256 lines. A further line is refused, and its sender is told.
- A line that finds no answer 30 times is given up, and its sender is told, so that one line that a plugin always fails on does not stop the chat.

## Consequences

- While such a plugin does not answer, no line of the instance is shown. Each line arrives late, or after 30 tries at the head of the queue not at all.
- The queue is in memory: a restart or a handover loses it. A line of a player who left is dropped.
- Without `hold` nothing changes, and [ADR-3197](ADR-3197-a-line-stays-when-its-readers-are-unknown.md) still keeps a line on its instance.
