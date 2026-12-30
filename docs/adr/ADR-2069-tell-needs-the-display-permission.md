# ADR-2069. `tell` sends every text with `host:display/write`

## Context

A call of the SDK that shows a text takes `impl Into<Text>` ([ADR-0671](ADR-0671-the-api-of-the-sdk-has-one-form-for-each-idea.md)). `tell` sent a plain string with `host:players/message`, and `tell_styled` sent a styled text with `host:display/write`. A component imports what its code can call, so one `tell` that chose between the two by its argument would need both permissions.

## Decision

`Ctx::tell` sends every text with `message` of `host:display/write`. `tell_styled` is removed. The WIT contracts do not change.

## Consequences

A plugin that used `tell` with `host:players/message` must request `host:display/write` instead, and an admin must grant it. That permission is wider: it also allows titles, boss bars, the tab list and the other calls of `host:display/write`. A plugin that only sends messages cannot ask for less through the SDK. `Ctx::send_player_message` still needs `host:players/message`.
