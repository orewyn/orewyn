# ADR-0630. The answer to resolved words is bounded

## Context

`host:commands/run.resolve` bounded only the size of its request ([ADR-0598](ADR-0598-a-plugin-resolves-words-of-its-own.md)). A request of 32 KiB holds about 2,700 lines of `entities @e`, and each put every entity into the answer, which the host built before any plugin limit applied.

## Decision

- One request takes at most 128 words.
- The words of one request match at most 65,536 entities and players together, counted word by word while the answer is collected.
- Past a limit the answer is an `error` and holds no values.

## Consequences

- A plugin that needs more words makes more calls, which count in the bounds of `run`.
- A selector that matches more than 65,536 entities cannot be resolved; the plugin narrows it, for example with `limit` or `type`.
- Before the count is checked, one word can hold every entity of the instance once, as a typed selector does.
