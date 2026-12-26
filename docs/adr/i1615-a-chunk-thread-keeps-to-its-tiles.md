# i1615. A chunk thread keeps to its tiles

Status: accepted

## Context

A generator plugin has one copy for each thread that calls it ([ADR 0400](0400-a-generator-copy-for-each-worker.md)), and each copy has its own memory. A generator keeps the terrain and decorations that it made, because the next chunks near them need them again. Chunks went to any thread, and each thread took whichever copy was idle, so every copy made most of the same terrain and decorations.

## Decision

A chunk thread takes the oldest handed out step that lies in one of its tiles of 16 by 16 chunks, and the oldest of all when it has none. A spare copy goes back to the thread that it answered last.

## Consequences

Copies repeat less of each other's work. A step can wait behind later ones for as long as the handed out steps, at most 32 for each thread. No thread stands idle while a step waits. The chunks do not change, because a step depends only on what it reads. Upgrade path: memory that the copies share.
