# ADR-0761. Plugins read the texts of a team with their styles

## Context

`host:scoreboard/read.teams` gives the title, prefix and suffix as plain text, and `set-team` replaces the whole team. A plugin that changed one option of a team that another plugin styled dropped its colours ([ADR-0742](ADR-0742-the-instance-keeps-the-teams.md)).

## Decision

- `host:scoreboard/read.styled-teams` gives the same list as `teams` with each text in the wire form that `set-team` takes. `teams` stays, so a built plugin keeps working.
- The SDK's `TeamInfo` holds `Text`s, and `TeamInfo::team` gives the `Team` to write back.

## Consequences

A plugin that used a text of `TeamInfo` as a `String` calls `plain_text()` when it is built with the new SDK. `teams` has no caller in the SDK any more.
