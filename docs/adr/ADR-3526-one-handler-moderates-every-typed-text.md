# ADR-3526. One handler moderates every typed text

## Context

A moderation plugin subscribes to each event that carries typed text, with `closed = true` on each ([ADR-3521](ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)). One that forgets an event, or was written before it existed, lets that text through.

## Decision

- `#[orewyn::moderate]` marks one method that gets the player, the kind of text and the texts, and answers `Allow`, `Replace` or `Refuse` with a reason.
- The macro subscribes the plugin to every event with typed text, always with `closed = true`. It writes one line for each into the `orewyn:subscriptions` section of the module, as commands are declared in code ([ADR-0187](ADR-0187-commands-are-declared-in-code.md)). The manifest that the host reads, and that the admin sees, holds them.
- The list is in the SDK, not the host. A kind that a new Orewyn adds reaches a plugin when it is built again. An older build is not subscribed to an event that its code cannot answer.
- `Replace` takes one text for each that was given. For a kind that cannot be replaced, or another number of texts, the text is refused.
- Each of these events has a `reason` field, as login has. The host tells it to the player when the event is cancelled: a handler that decides cannot send a message ([ADR-0041](ADR-0041-read-only-calls-in-decide.md)).
- An `on` handler of one of these events in the same block does not compile.

## Consequences

- A change of the host's events alone does not moderate more text. Authors build again.
- Two moderators that replace the same text do not chain: one value wins, as for every replaced field. A moderator that must have the last word refuses.
- `orewyn:player/custom-click` has no `cancel` field yet (#3559), and the text of command blocks has none, so neither is part of the handler.
