# ADR-0044. Raise login and join events

## Context

Plugins need to refuse a login and to set what a joining player sees.

## Decision

`orewyn:player/login` is raised after the session check and before login success. Its fields are `cancel` (Veto, fail closed) and `reason` (Value, fail open). A login check that times out or traps refuses the login, and the reason says so. The edge waits at least 5 seconds for the answer before it refuses a login as busy. Apply re-checks the player limit, so with one free slot and two logins the first in raise order joins.

`orewyn:player/join` is raised when the player enters play. `tab-header` and `tab-footer` are Pipeline fields. Join has no Cancel.

Plugins cannot change authentication.

## Consequences

A broken ban plugin blocks logins until the admin disables it, which is the safe failure.
