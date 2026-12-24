# i0168. A span of a text can suggest a command

Status: accepted

## Context

Vanilla shows the position that `locate` prints as a text that a click turns into a teleport command. A neutral `Text` carried only words, a colour and a style.

## Decision

A span of a `Text` can carry a suggestion: the command that a click puts into the chat field, and the translation key that a hover shows. The kernel sets it. The plugin contracts and the SDK do not carry it, and nothing runs a command on a click without the player.

## Consequences

`locate` answers as vanilla does. A plugin cannot make its own text clickable until a contract carries the suggestion.
