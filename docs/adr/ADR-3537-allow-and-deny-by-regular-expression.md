# ADR-3537. Permission plugins allow and deny by regular expression

## Context

A permission plugin allows and denies names and names that end in `*` ([ADR-3528](ADR-3528-plugins-allow-and-deny-permissions-to-players.md)). One that wants all home permissions from 1 to 5, or every ban under a day, has to name each one.

## Decision

- `host:permissions/write.set` takes two more lists, `allow-matching` and `deny-matching`, with one regular expression a line. The SDK has `allow_matching` and `deny_matching`. They are lists of their own, because a name may hold any visible character, so no mark could tell an expression from a name.
- An expression matches a whole name, is compiled as those of `named-permission-patterns` ([ADR-3536](ADR-3536-permissions-by-regular-expression.md)) and matches in linear time. It needs no fixed text: a permission plugin may speak of the permissions of every plugin, as `*` does.
- It is at most 256 bytes and 64 KiB compiled, and one plugin has at most 64 for one player. A list over a limit or with a wrong expression is refused whole, and what was set before stays.
- A name decides before an expression, and an expression before a `*`. A denial wins between two of a kind.
- The instance keeps each compiled expression once, however many players have it, and drops those that no player has.
- `host:permissions/read.values` cannot name the values that an expression covers, so it also returns the expressions that can match a name of the family, as `allowed-matching` and `denied-matching`.

## Consequences

- A check of a player with no expression costs what it did. With expressions, it tries each one.
- A plugin that reads the values of a family applies the returned expressions itself to a value that no list names.
