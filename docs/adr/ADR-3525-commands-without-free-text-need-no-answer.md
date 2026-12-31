# ADR-3525. A command with no free text needs no answer

## Context

With `closed = true` on `orewyn:player/command` a plugin that does not answer cancelled every command that a player typed ([ADR-3521](ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)), so operators were locked out of the game. A moderation plugin checks what players write, and most commands write nothing.

## Decision

- A command of a player needs no answer when it matches a command that its sender may run and no argument holds free text. This holds for a clicked sign's command too.
- One table over the argument kinds says which do, and a new kind does not compile until it has a row. Choices, numbers, times, flags, UUIDs and places hold none.
- A player or entity argument holds none when the word is a selector with no options, a UUID, or 1 to 16 letters, digits and `_`, as the name of an account is.
- Every other kind holds free text, also one that names something, such as an item or a world: the matcher takes any word for it.
- A line that matches no command, and a line with a signed message, hold free text.
- A plugin that does answer can still cancel any command.

## Consequences

- While a check fails, `/gamemode`, `/tp` or `/stop` work, and a command with an item, a resource or a score holder does not.
- A selector with options, such as `@e[type=cow]`, is refused while the check fails.
- One word of up to 16 characters can pass as a player's name. A command of a plugin then fails unless someone online has it; a built-in command may tell its sender that there is no such player.
- A plugin that checks a command for anything but its text, such as a command log that refuses what it cannot record, can no longer rely on `closed` for commands with no free text.
