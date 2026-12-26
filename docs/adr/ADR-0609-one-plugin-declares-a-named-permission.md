# ADR-0609. One plugin declares a named permission

## Context

The levels of the named permissions of all plugins form one table. A plugin ID states its own namespace, so a plugin could declare a permission of another, or the name that another's command generates, at level 0, and open that command to every player.

## Decision

A name is in one manifest. A start or a reload with a name in two is refused, as for a command name. We do not take the highest level instead: a plugin could then raise another's level and lock players out of its commands, without a word to the admin.

## Consequences

Two plugins cannot share a named permission, also when they come in one package. One declares it and checks it, and offers the other a contract if it needs the answer.
