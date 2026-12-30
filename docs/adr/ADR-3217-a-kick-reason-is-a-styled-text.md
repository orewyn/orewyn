# ADR-3217. A kick reason is a styled text

## Context

`kick` of `host:clients/manage` took `reason: string`, so a plugin could not style what the client shows as it leaves, unlike every other text that it shows.

## Decision

- `kick` takes `reason: list<u8>`, a `text` in the wire form of `host:display`, and `Ctx::kick` takes `impl Into<Text>`.
- The function changes in place, not as a second one beside it: the SDK is a preview ([ADR-0074](ADR-0074-the-sdk-is-a-preview.md)).
- The host reads the reason as it reads a text of `host:display`: a part that the client cannot read is refused, and plugin clicks are dropped.

## Consequences

A plugin that calls `kick` must be built again. A call with a `&str` or a `String` stays as it is; one with a `&String` must pass `&str` or `String`.
