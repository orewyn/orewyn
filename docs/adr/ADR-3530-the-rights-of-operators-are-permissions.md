# ADR-3530. The rights of operators are permissions

## Context

[ADR-3529](ADR-3529-every-command-has-a-permission.md) gave every command a permission. Selectors, game master blocks, building at the spawn, hearing commands and the warnings for operators still compared the operator level, so a player who may run `/give` by permission was refused `/give @s`.

## Decision

- Each right has a permission of Orewyn with the operator level of before as its default: `orewyn:selector` (2), `orewyn:game-master-blocks` (2), `orewyn:spawn-protection.bypass` (1), `orewyn:notify.commands` (1) and `orewyn:notify.warnings` (3).
- One permission covers all that only a game master does in creative mode, as one check of vanilla does.
- They are in the same table as the permissions of commands, so `commands.permissions` sets their level and `has-permission` answers for them.
- A sign, a function or a lectern keeps its selectors at its own level, as it keeps its commands.
- A player who waits for a permission plugin ([ADR-3531](ADR-3531-a-player-waits-for-the-permission-plugin.md)) has none of these rights, operators included.
- Joining a full instance stays `bypassesPlayerLimit` of the ops file, because a login is decided before a plugin can say anything.

## Consequences

- `*` and `orewyn:*` cover these rights too.
- `orewyn:game-master-blocks` is worth operator level 2, because signs and command blocks run at that level.
- The client still gets the operator level alone, so the vanilla client opens no game master block screen below level 2.
