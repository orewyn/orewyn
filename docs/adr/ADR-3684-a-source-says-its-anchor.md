# ADR-3684. A command source says its anchor, and an entity says its place

## Context

A plugin that takes `/execute` needs the world and the rotation of the entities that a selector finds, and must say that a line counts from the eyes. `fetch_data` answers a tick later, after the line has to run.

## Decision

- An entity that a command names or `resolve` finds has its world and its rotation, as they are at that time.
- A command source has `eyes`. It is `true` where `^` and `facing` count from the eyes of the executor. The instance sets it on the source that it gives a plugin, and reads it from the source that a plugin passes back.
- On the host call, `eyes` is the last byte of `place`, after the position and rotation.

## Consequences

- A plugin that changes the position of a source sets `eyes` to `false` itself, as `positioned` does.
- Every plugin is built again, as after any change to a contract before the API freeze ([ADR-3593](ADR-3593-a-contract-keeps-its-version-until-the-api-freeze.md)).
