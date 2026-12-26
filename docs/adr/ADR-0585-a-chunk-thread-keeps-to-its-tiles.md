# ADR-0585. A chunk thread keeps to its tiles

## Context

A generator plugin has one copy for each thread that calls it ([ADR-0201](ADR-0201-a-generator-copy-for-each-worker.md)), and each copy keeps the terrain and decorations that it made. Chunks that go to any thread make every copy compute much of the same.

## Decision

A chunk thread takes the oldest handed out step that lies in one of its tiles of 16 by 16 chunks, and the oldest of all when it has none. A spare copy goes back to the thread that it answered last.

## Consequences

A step can wait behind later ones, at most 32 handed out steps for each thread. No thread stands idle while a step waits, and the chunks do not change.
